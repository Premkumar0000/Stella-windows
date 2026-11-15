//! GST return working reports (GSTR-1 sections, GSTR-3B summary, HSN summary).
//! These prepare figures for filing; filing itself happens on the GST portal (or via the GST offline tool).

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use crate::common;
use crate::error::Result;
use crate::reports::{Column, Report};

const fn col(key: &'static str, label: &'static str, kind: &'static str) -> Column {
    Column { key, label, kind }
}

/// B2C inter-state invoices above this value go to B2CL (₹1,00,000 from 1 Aug 2024).
const B2CL_LIMIT: i64 = 1_00_000_00;

fn rows(conn: &Connection, sql: &str, p: &[&dyn rusqlite::ToSql], n: usize) -> Result<Vec<Vec<Value>>> {
    let mut stmt = conn.prepare(sql)?;
    let it = stmt.query_map(p, |r| {
        (0..n)
            .map(|i| {
                let v: rusqlite::types::Value = r.get(i)?;
                Ok(match v {
                    rusqlite::types::Value::Integer(x) => json!(x),
                    rusqlite::types::Value::Text(t) => json!(t),
                    rusqlite::types::Value::Real(f) => json!(f),
                    _ => Value::Null,
                })
            })
            .collect::<rusqlite::Result<Vec<Value>>>()
    })?;
    Ok(it.collect::<std::result::Result<_, _>>()?)
}

fn money_totals(rows: &[Vec<Value>], cols: &[Column]) -> Vec<Value> {
    cols.iter()
        .enumerate()
        .map(|(i, c)| {
            if i == 0 {
                json!("Total")
            } else if c.kind == "money" {
                json!(rows.iter().filter_map(|r| r[i].as_i64()).sum::<i64>())
            } else {
                Value::Null
            }
        })
        .collect()
}

fn report(title: &str, from: &str, to: &str, columns: Vec<Column>, rows: Vec<Vec<Value>>, note: Option<&str>) -> Report {
    let totals = Some(money_totals(&rows, &columns));
    Report {
        title: title.into(),
        subtitle: Some(format!("{from} to {to}")),
        columns,
        rows,
        totals,
        emphasis: vec![],
        note: note.map(str::to_string),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gstr1 {
    pub b2b: Report,
    pub b2cl: Report,
    pub b2cs: Report,
    pub cdnr: Report,
    pub hsn: Report,
    pub docs: Report,
}

pub fn gstr1(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<Gstr1> {
    let p: [&dyn rusqlite::ToSql; 3] = [&business_id, &from, &to];
    let rate_cols = || {
        vec![
            col("rate", "Rate", "percent"),
            col("taxable", "Taxable value", "money"),
            col("igst", "IGST", "money"),
            col("cgst", "CGST", "money"),
            col("sgst", "SGST/UTGST", "money"),
            col("cess", "Cess", "money"),
        ]
    };

    let mut b2b_cols = vec![
        col("gstin", "Recipient GSTIN", "text"),
        col("party", "Recipient", "text"),
        col("number", "Invoice no.", "text"),
        col("date", "Date", "date"),
        col("value", "Invoice value", "money"),
        col("pos", "Place of supply", "text"),
    ];
    b2b_cols.extend(rate_cols());
    let b2b = rows(
        conn,
        "SELECT d.party_gstin, d.party_name, d.doc_number, d.doc_date, d.grand_total, d.place_of_supply, l.gst_rate,
                sum(l.taxable), sum(l.igst), sum(l.cgst), sum(l.sgst + l.utgst), sum(l.cess)
         FROM documents d JOIN document_lines l ON l.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type = 'sale_invoice' AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
           AND d.party_gstin IS NOT NULL
         GROUP BY d.id, l.gst_rate ORDER BY d.doc_date, d.doc_number",
        &p,
        12,
    )?;
    // Invoice value repeats on each rate row (as GSTR-1 expects); don't total it.
    let mut b2b_r = report("B2B invoices (4A)", from, to, b2b_cols, b2b, Some("Invoice value repeats on each tax-rate line, as in the GSTR-1 format."));
    if let Some(t) = b2b_r.totals.as_mut() {
        t[4] = Value::Null;
    }

    let mut b2cl_cols = vec![col("number", "Invoice no.", "text"), col("date", "Date", "date"), col("value", "Invoice value", "money"), col("pos", "Place of supply", "text")];
    b2cl_cols.extend(rate_cols());
    let b2cl = rows(
        conn,
        &format!(
            "SELECT d.doc_number, d.doc_date, d.grand_total, d.place_of_supply, l.gst_rate, sum(l.taxable), sum(l.igst), sum(l.cgst),
                    sum(l.sgst + l.utgst), sum(l.cess)
             FROM documents d JOIN document_lines l ON l.document_id = d.id
             WHERE d.business_id = ?1 AND d.doc_type = 'sale_invoice' AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
               AND d.party_gstin IS NULL AND d.supply_type = 'inter' AND d.grand_total > {B2CL_LIMIT}
             GROUP BY d.id, l.gst_rate ORDER BY d.doc_date"
        ),
        &p,
        10,
    )?;
    let mut b2cl_r = report("B2C large invoices (5)", from, to, b2cl_cols, b2cl, Some("Inter-state sales to unregistered buyers above ₹1,00,000."));
    if let Some(t) = b2cl_r.totals.as_mut() {
        t[2] = Value::Null;
    }

    let mut b2cs_cols = vec![col("pos", "Place of supply", "text"), col("type", "Supply", "text")];
    b2cs_cols.extend(rate_cols());
    let b2cs = rows(
        conn,
        &format!(
            "SELECT d.place_of_supply, CASE d.supply_type WHEN 'inter' THEN 'Inter-state' ELSE 'Intra-state' END, l.gst_rate,
                    sum(s * l.taxable), sum(s * l.igst), sum(s * l.cgst), sum(s * (l.sgst + l.utgst)), sum(s * l.cess)
             FROM (SELECT *, CASE doc_type WHEN 'sale_return' THEN -1 ELSE 1 END AS s FROM documents) d
             JOIN document_lines l ON l.document_id = d.id
             WHERE d.business_id = ?1 AND d.doc_type IN ('sale_invoice', 'sale_return') AND d.status = 'issued'
               AND d.doc_date BETWEEN ?2 AND ?3 AND d.party_gstin IS NULL
               AND NOT (d.doc_type = 'sale_invoice' AND d.supply_type = 'inter' AND d.grand_total > {B2CL_LIMIT})
             GROUP BY d.place_of_supply, d.supply_type, l.gst_rate ORDER BY 1, 3"
        ),
        &p,
        8,
    )?;
    let b2cs_r = report("B2C small (7)", from, to, b2cs_cols, b2cs, Some("Net of credit notes issued to unregistered buyers."));

    let mut cdnr_cols = vec![
        col("gstin", "Recipient GSTIN", "text"),
        col("party", "Recipient", "text"),
        col("number", "Note no.", "text"),
        col("date", "Date", "date"),
        col("original", "Against invoice", "text"),
        col("value", "Note value", "money"),
    ];
    cdnr_cols.extend(rate_cols());
    let cdnr = rows(
        conn,
        "SELECT d.party_gstin, d.party_name, d.doc_number, d.doc_date, o.doc_number, d.grand_total, l.gst_rate, sum(l.taxable),
                sum(l.igst), sum(l.cgst), sum(l.sgst + l.utgst), sum(l.cess)
         FROM documents d JOIN document_lines l ON l.document_id = d.id LEFT JOIN documents o ON o.id = d.source_doc_id
         WHERE d.business_id = ?1 AND d.doc_type = 'sale_return' AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
           AND d.party_gstin IS NOT NULL
         GROUP BY d.id, l.gst_rate ORDER BY d.doc_date",
        &p,
        12,
    )?;
    let mut cdnr_r = report("Credit notes — registered (9B)", from, to, cdnr_cols, cdnr, None);
    if let Some(t) = cdnr_r.totals.as_mut() {
        t[5] = Value::Null;
    }

    let hsn_cols = vec![
        col("type", "B2B / B2C", "text"),
        col("hsn", "HSN/SAC", "text"),
        col("desc", "Description", "text"),
        col("uqc", "UQC", "text"),
        col("qty", "Total quantity", "qty"),
        col("rate", "Rate", "percent"),
        col("taxable", "Taxable value", "money"),
        col("igst", "IGST", "money"),
        col("cgst", "CGST", "money"),
        col("sgst", "SGST/UTGST", "money"),
        col("cess", "Cess", "money"),
    ];
    let hsn = rows(
        conn,
        "SELECT CASE WHEN d.party_gstin IS NOT NULL THEN 'B2B' ELSE 'B2C' END, coalesce(l.hsn_sac, '—'), min(l.item_name), l.unit_code,
                sum(s * l.qty), l.gst_rate, sum(s * l.taxable), sum(s * l.igst), sum(s * l.cgst), sum(s * (l.sgst + l.utgst)), sum(s * l.cess)
         FROM (SELECT *, CASE doc_type WHEN 'sale_return' THEN -1 ELSE 1 END AS s FROM documents) d
         JOIN document_lines l ON l.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type IN ('sale_invoice', 'sale_return') AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
         GROUP BY 1, l.hsn_sac, l.unit_code, l.gst_rate ORDER BY 1, 2",
        &p,
        11,
    )?;
    let hsn_r = report("HSN summary (12)", from, to, hsn_cols, hsn, Some("Reported separately for B2B and B2C supplies, as required from April 2025. Lines without HSN are marked —."));

    let docs_cols = vec![
        col("type", "Document type", "text"),
        col("from", "From no.", "text"),
        col("to", "To no.", "text"),
        col("total", "Total issued", "text"),
        col("cancelled", "Cancelled", "text"),
        col("net", "Net issued", "text"),
    ];
    let docs = rows(
        conn,
        "SELECT CASE doc_type WHEN 'sale_invoice' THEN 'Invoices for outward supply' ELSE 'Credit notes' END,
                min(doc_number), max(doc_number), count(*), sum(status = 'cancelled'), count(*) - sum(status = 'cancelled')
         FROM documents WHERE business_id = ?1 AND doc_type IN ('sale_invoice', 'sale_return') AND doc_date BETWEEN ?2 AND ?3
         GROUP BY doc_type",
        &p,
        6,
    )?;
    let docs_r = Report {
        title: "Documents issued (13)".into(),
        subtitle: Some(format!("{from} to {to}")),
        columns: docs_cols,
        rows: docs,
        totals: None,
        emphasis: vec![],
        note: Some("From/To shows the lowest and highest numbers in the period.".into()),
    };

    Ok(Gstr1 { b2b: b2b_r, b2cl: b2cl_r, b2cs: b2cs_r, cdnr: cdnr_r, hsn: hsn_r, docs: docs_r })
}

/// GSTR-3B working summary.
pub fn gstr3b(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<Report> {
    let ctx = common::business_ctx(conn, business_id)?;
    let out = |rate_cond: &str| -> Result<[i64; 5]> {
        Ok(conn.query_row(
            &format!(
                "SELECT coalesce(sum(s * l.taxable), 0), coalesce(sum(s * l.igst), 0), coalesce(sum(s * l.cgst), 0),
                        coalesce(sum(s * (l.sgst + l.utgst)), 0), coalesce(sum(s * l.cess), 0)
                 FROM (SELECT *, CASE doc_type WHEN 'sale_return' THEN -1 ELSE 1 END AS s FROM documents) d
                 JOIN document_lines l ON l.document_id = d.id
                 WHERE d.business_id = ?1 AND d.doc_type IN ('sale_invoice', 'sale_return') AND d.status = 'issued'
                   AND d.doc_date BETWEEN ?2 AND ?3 AND {rate_cond}"
            ),
            params![business_id, from, to],
            |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
        )?)
    };
    let taxable = out("l.gst_rate > 0")?;
    let nil = out("l.gst_rate = 0")?;
    let itc_docs: [i64; 5] = conn.query_row(
        "SELECT coalesce(sum(s * l.taxable), 0), coalesce(sum(s * l.igst), 0), coalesce(sum(s * l.cgst), 0),
                coalesce(sum(s * (l.sgst + l.utgst)), 0), coalesce(sum(s * l.cess), 0)
         FROM (SELECT *, CASE doc_type WHEN 'purchase_return' THEN -1 ELSE 1 END AS s FROM documents) d
         JOIN document_lines l ON l.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type IN ('purchase_bill', 'purchase_return') AND d.status = 'issued'
           AND d.doc_date BETWEEN ?2 AND ?3 AND l.gst_rate > 0",
        params![business_id, from, to],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
    )?;
    let itc_exp: [i64; 5] = conn.query_row(
        "SELECT coalesce(sum(taxable), 0), coalesce(sum(igst), 0), coalesce(sum(cgst), 0), coalesce(sum(sgst + utgst), 0), 0
         FROM cash_entries WHERE business_id = ?1 AND entry_type = 'expense' AND status = 'recorded' AND gst_rate > 0
           AND entry_date BETWEEN ?2 AND ?3",
        params![business_id, from, to],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
    )?;
    let claim = ctx.charges_gst();
    let itc: [i64; 5] = std::array::from_fn(|i| if claim { itc_docs[i] + itc_exp[i] } else { 0 });
    let row = |label: &str, v: [i64; 5], with_taxable: bool| {
        vec![json!(label), if with_taxable { json!(v[0]) } else { Value::Null }, json!(v[1]), json!(v[2]), json!(v[3]), json!(v[4])]
    };
    let net: [i64; 5] = std::array::from_fn(|i| if i == 0 { 0 } else { taxable[i] - itc[i] });
    let rows = vec![
        row("3.1(a) Outward taxable supplies", taxable, true),
        row("3.1(c) Nil-rated / exempt supplies", nil, true),
        row("4(A)(5) Eligible ITC — purchases & expenses", itc, false),
        row("Tax payable after ITC (before cross-utilisation)", net, false),
    ];
    Ok(Report {
        title: "GSTR-3B summary".into(),
        subtitle: Some(format!("{from} to {to}")),
        columns: vec![
            col("section", "Section", "text"),
            col("taxable", "Taxable value", "money"),
            col("igst", "IGST", "money"),
            col("cgst", "CGST", "money"),
            col("sgst", "SGST/UTGST", "money"),
            col("cess", "Cess", "money"),
        ],
        rows,
        totals: None,
        emphasis: vec![3],
        note: Some(if claim {
            "Working figures only. Check ITC against GSTR-2B and apply the IGST/CGST/SGST set-off order on the GST portal. Negative payable means credit carried forward.".into()
        } else {
            "Composition and unregistered businesses cannot claim input tax credit. Composition dealers file CMP-08/GSTR-4 instead of GSTR-3B.".into()
        }),
    })
}

fn rupees(p: i64) -> Value {
    json!((p as f64) / 100.0)
}
fn rate(bp: i64) -> Value {
    json!((bp as f64) / 100.0)
}
fn dmy(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 { format!("{}-{}-{}", p[2], p[1], p[0]) } else { iso.to_string() }
}

/// GSTR-1 in the JSON layout used by the GST offline tool / portal upload (one tax period).
/// Always check it in the GST offline tool before uploading.
pub fn gstr1_json(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<Value> {
    use std::collections::BTreeMap;
    if from.get(0..7) != to.get(0..7) {
        return Err(crate::error::DbError::Validation("GSTR-1 JSON is prepared for one month at a time".into()));
    }
    let gstin: Option<String> = conn.query_row("SELECT gstin FROM businesses WHERE id = ?1", [business_id], |r| r.get(0))?;
    let gstin = gstin.ok_or_else(|| crate::error::DbError::Validation("Add your GSTIN in Settings first".into()))?;
    let fp = format!("{}{}", &from[5..7], &from[0..4]);
    let p: [&dyn rusqlite::ToSql; 3] = [&business_id, &from, &to];
    let item = |r: &Vec<Value>, at: usize, n: usize| {
        json!({ "num": n, "itm_det": { "rt": rate(r[at].as_i64().unwrap_or(0)), "txval": rupees(r[at + 1].as_i64().unwrap_or(0)),
            "iamt": rupees(r[at + 2].as_i64().unwrap_or(0)), "camt": rupees(r[at + 3].as_i64().unwrap_or(0)),
            "samt": rupees(r[at + 4].as_i64().unwrap_or(0)), "csamt": rupees(r[at + 5].as_i64().unwrap_or(0)) } })
    };

    // B2B: ctin → invoices → rate lines
    let b2b_rows = rows(
        conn,
        "SELECT d.party_gstin, d.doc_number, d.doc_date, d.grand_total, d.place_of_supply, l.gst_rate,
                sum(l.taxable), sum(l.igst), sum(l.cgst), sum(l.sgst + l.utgst), sum(l.cess)
         FROM documents d JOIN document_lines l ON l.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type = 'sale_invoice' AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
           AND d.party_gstin IS NOT NULL GROUP BY d.id, l.gst_rate ORDER BY d.party_gstin, d.doc_date, d.doc_number",
        &p,
        11,
    )?;
    let mut b2b: BTreeMap<String, BTreeMap<String, (Value, Vec<Value>)>> = BTreeMap::new();
    for r in &b2b_rows {
        let ctin = r[0].as_str().unwrap_or_default().to_string();
        let inum = r[1].as_str().unwrap_or_default().to_string();
        let e = b2b.entry(ctin).or_default().entry(inum.clone()).or_insert_with(|| {
            (json!({ "inum": inum, "idt": dmy(r[2].as_str().unwrap_or("")), "val": rupees(r[3].as_i64().unwrap_or(0)),
                     "pos": r[4], "rchrg": "N", "inv_typ": "R" }), vec![])
        });
        let n = e.1.len() + 1;
        e.1.push(item(r, 5, n));
    }
    let b2b: Vec<Value> = b2b
        .into_iter()
        .map(|(ctin, invs)| {
            let inv: Vec<Value> = invs.into_values().map(|(mut h, itms)| { h["itms"] = json!(itms); h }).collect();
            json!({ "ctin": ctin, "inv": inv })
        })
        .collect();

    // B2CS: by supply type, place of supply and rate
    let b2cs: Vec<Value> = rows(
        conn,
        &format!(
            "SELECT CASE d.supply_type WHEN 'inter' THEN 'INTER' ELSE 'INTRA' END, d.place_of_supply, l.gst_rate,
                    sum(s * l.taxable), sum(s * l.igst), sum(s * l.cgst), sum(s * (l.sgst + l.utgst)), sum(s * l.cess)
             FROM (SELECT *, CASE doc_type WHEN 'sale_return' THEN -1 ELSE 1 END AS s FROM documents) d
             JOIN document_lines l ON l.document_id = d.id
             WHERE d.business_id = ?1 AND d.doc_type IN ('sale_invoice', 'sale_return') AND d.status = 'issued'
               AND d.doc_date BETWEEN ?2 AND ?3 AND d.party_gstin IS NULL
               AND NOT (d.doc_type = 'sale_invoice' AND d.supply_type = 'inter' AND d.grand_total > {B2CL_LIMIT})
             GROUP BY 1, 2, 3"
        ),
        &p,
        8,
    )?
    .iter()
    .map(|r| {
        json!({ "sply_ty": r[0], "pos": r[1], "typ": "OE", "rt": rate(r[2].as_i64().unwrap_or(0)), "txval": rupees(r[3].as_i64().unwrap_or(0)),
                "iamt": rupees(r[4].as_i64().unwrap_or(0)), "camt": rupees(r[5].as_i64().unwrap_or(0)),
                "samt": rupees(r[6].as_i64().unwrap_or(0)), "csamt": rupees(r[7].as_i64().unwrap_or(0)) })
    })
    .collect();

    // B2CL: pos → invoices
    let b2cl_rows = rows(
        conn,
        &format!(
            "SELECT d.place_of_supply, d.doc_number, d.doc_date, d.grand_total, l.gst_rate, sum(l.taxable), sum(l.igst), 0, 0, sum(l.cess)
             FROM documents d JOIN document_lines l ON l.document_id = d.id
             WHERE d.business_id = ?1 AND d.doc_type = 'sale_invoice' AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
               AND d.party_gstin IS NULL AND d.supply_type = 'inter' AND d.grand_total > {B2CL_LIMIT}
             GROUP BY d.id, l.gst_rate ORDER BY d.place_of_supply, d.doc_date"
        ),
        &p,
        10,
    )?;
    let mut b2cl: BTreeMap<String, BTreeMap<String, (Value, Vec<Value>)>> = BTreeMap::new();
    for r in &b2cl_rows {
        let pos = r[0].as_str().unwrap_or_default().to_string();
        let inum = r[1].as_str().unwrap_or_default().to_string();
        let e = b2cl.entry(pos).or_default().entry(inum.clone()).or_insert_with(|| {
            (json!({ "inum": inum, "idt": dmy(r[2].as_str().unwrap_or("")), "val": rupees(r[3].as_i64().unwrap_or(0)) }), vec![])
        });
        let n = e.1.len() + 1;
        e.1.push(item(r, 4, n));
    }
    let b2cl: Vec<Value> = b2cl
        .into_iter()
        .map(|(pos, invs)| json!({ "pos": pos, "inv": invs.into_values().map(|(mut h, i)| { h["itms"] = json!(i); h }).collect::<Vec<_>>() }))
        .collect();

    // CDNR: credit notes to registered buyers
    let cdn_rows = rows(
        conn,
        "SELECT d.party_gstin, d.doc_number, d.doc_date, d.grand_total, d.place_of_supply, l.gst_rate,
                sum(l.taxable), sum(l.igst), sum(l.cgst), sum(l.sgst + l.utgst), sum(l.cess)
         FROM documents d JOIN document_lines l ON l.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type = 'sale_return' AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
           AND d.party_gstin IS NOT NULL GROUP BY d.id, l.gst_rate ORDER BY d.party_gstin, d.doc_date",
        &p,
        11,
    )?;
    let mut cdnr: BTreeMap<String, BTreeMap<String, (Value, Vec<Value>)>> = BTreeMap::new();
    for r in &cdn_rows {
        let ctin = r[0].as_str().unwrap_or_default().to_string();
        let num = r[1].as_str().unwrap_or_default().to_string();
        let e = cdnr.entry(ctin).or_default().entry(num.clone()).or_insert_with(|| {
            (json!({ "ntty": "C", "nt_num": num, "nt_dt": dmy(r[2].as_str().unwrap_or("")), "val": rupees(r[3].as_i64().unwrap_or(0)),
                     "pos": r[4], "rchrg": "N", "inv_typ": "R" }), vec![])
        });
        let n = e.1.len() + 1;
        e.1.push(item(r, 5, n));
    }
    let cdnr: Vec<Value> = cdnr
        .into_iter()
        .map(|(ctin, nts)| json!({ "ctin": ctin, "nt": nts.into_values().map(|(mut h, i)| { h["itms"] = json!(i); h }).collect::<Vec<_>>() }))
        .collect();

    // HSN — separate B2B and B2C lists
    let hsn_rows = rows(
        conn,
        "SELECT CASE WHEN d.party_gstin IS NOT NULL THEN 'b2b' ELSE 'b2c' END, coalesce(l.hsn_sac, ''), min(l.item_name), l.unit_code,
                sum(s * l.qty), l.gst_rate, sum(s * l.taxable), sum(s * l.igst), sum(s * l.cgst), sum(s * (l.sgst + l.utgst)), sum(s * l.cess)
         FROM (SELECT *, CASE doc_type WHEN 'sale_return' THEN -1 ELSE 1 END AS s FROM documents) d
         JOIN document_lines l ON l.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type IN ('sale_invoice', 'sale_return') AND d.status = 'issued' AND d.doc_date BETWEEN ?2 AND ?3
         GROUP BY 1, l.hsn_sac, l.unit_code, l.gst_rate ORDER BY 1, 2",
        &p,
        11,
    )?;
    let mut hsn_b2b = vec![];
    let mut hsn_b2c = vec![];
    for r in &hsn_rows {
        let target = if r[0] == json!("b2b") { &mut hsn_b2b } else { &mut hsn_b2c };
        let n = target.len() + 1;
        target.push(json!({
            "num": n, "hsn_sc": r[1], "desc": r[2], "uqc": r[3], "qty": json!((r[4].as_i64().unwrap_or(0) as f64) / 1000.0),
            "rt": rate(r[5].as_i64().unwrap_or(0)), "txval": rupees(r[6].as_i64().unwrap_or(0)), "iamt": rupees(r[7].as_i64().unwrap_or(0)),
            "camt": rupees(r[8].as_i64().unwrap_or(0)), "samt": rupees(r[9].as_i64().unwrap_or(0)), "csamt": rupees(r[10].as_i64().unwrap_or(0))
        }));
    }

    let docs = rows(
        conn,
        "SELECT CASE doc_type WHEN 'sale_invoice' THEN 1 ELSE 5 END, min(doc_number), max(doc_number), count(*), sum(status = 'cancelled')
         FROM documents WHERE business_id = ?1 AND doc_type IN ('sale_invoice', 'sale_return') AND doc_date BETWEEN ?2 AND ?3 GROUP BY doc_type",
        &p,
        5,
    )?;
    let doc_det: Vec<Value> = docs
        .iter()
        .map(|r| {
            let total = r[3].as_i64().unwrap_or(0);
            let cancel = r[4].as_i64().unwrap_or(0);
            json!({ "doc_num": r[0], "docs": [{ "num": 1, "from": r[1], "to": r[2], "totnum": total, "cancel": cancel, "net_issue": total - cancel }] })
        })
        .collect();

    Ok(json!({
        "gstin": gstin,
        "fp": fp,
        "version": "GST3.2",
        "hash": "hash",
        "b2b": b2b,
        "b2cl": b2cl,
        "b2cs": b2cs,
        "cdnr": cdnr,
        "hsn": { "hsn_b2b": hsn_b2b, "hsn_b2c": hsn_b2c },
        "doc_issue": { "doc_det": doc_det }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::tests::{doc, line};
    use crate::items::tests::rice;
    use crate::parties::tests::customer;
    use crate::testutil::setup;
    use crate::{documents, items, parties};

    #[test]
    fn gstr1_and_3b_sections() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let mut reg = customer("GST Buyer");
        reg.gst_treatment = "registered".into();
        reg.gstin = Some("29ABCDE1234F1ZW".into());
        reg.state_code = None;
        let reg = parties::create(&conn, &bid, &uid, &reg).unwrap();
        let walk = parties::create(&conn, &bid, &uid, &customer("Walk-in")).unwrap();
        documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(reg.id), vec![line(&it.id, 2_000, 100_00)])).unwrap();
        documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(walk.id), vec![line(&it.id, 1_000, 100_00)])).unwrap();
        let g = gstr1(&conn, &bid, "2026-04-01", "2027-03-31").unwrap();
        assert_eq!(g.b2b.rows.len(), 1);
        assert_eq!(g.b2b.rows[0][8], json!(10_00), "IGST for Karnataka buyer");
        assert_eq!(g.b2cs.rows.len(), 1);
        assert_eq!(g.hsn.rows.len(), 2, "B2B and B2C reported separately");
        assert_eq!(g.docs.rows[0][3], json!(2));

        // Test documents are dated 2026-11-14.
        let j = gstr1_json(&conn, &bid, "2026-11-01", "2026-11-30").unwrap();
        assert_eq!(j["gstin"], json!("27AAPFU0939F1ZV"));
        assert_eq!(j["b2b"][0]["ctin"], json!("29ABCDE1234F1ZW"));
        assert_eq!(j["b2b"][0]["inv"][0]["itms"][0]["itm_det"]["iamt"], json!(10.0));
        assert!(gstr1_json(&conn, &bid, "2026-04-01", "2027-03-31").is_err(), "one month only");

        let s = gstr3b(&conn, &bid, "2026-04-01", "2027-03-31").unwrap();
        assert_eq!(s.rows[0][1], json!(300_00));
        assert_eq!(s.rows[0][2], json!(10_00));
        assert_eq!(s.rows[0][3], json!(2_50));
    }
}
