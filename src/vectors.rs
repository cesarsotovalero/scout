//! What companies do, as vectors, so that a thesis in English finds companies that describe themselves
//! in Norwegian, and a company finds the ones like it.

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

use crate::model::{Client, unit_length};

/// The form that EmbeddingGemma was trained on. Other models read it as plain text.
fn document(industry: &str, activity: &str) -> String {
    let activity: String = activity.chars().take(MAX_CHARS).collect();
    format!("title: {industry} | text: {activity}")
}

pub fn query(text: &str) -> String {
    format!("task: search result | query: {text}")
}

/// Long purposes list everything a company may ever do. The start says what it does today.
const MAX_CHARS: usize = 600;
const BATCH: usize = 32;

/// Makes the vectors that are missing or out of date. It can be stopped and started again.
pub async fn update(db: &mut Connection, client: &Client) -> Result<usize> {
    let model = client.embedding_model().to_owned();
    let mut wanted = Vec::new();
    {
        let mut query = db.prepare(
            "SELECT p.company_id, p.industry_name, p.activity, v.text_hash
             FROM profile p LEFT JOIN vector v ON v.company_id = p.company_id AND v.model = ?1
             ORDER BY p.company_id",
        )?;
        let mut rows = query.query([&model])?;
        while let Some(r) = rows.next()? {
            let text = document(&r.get::<_, String>(1)?, &r.get::<_, String>(2)?);
            let hash: String = Sha256::digest(&text).iter().map(|b| format!("{b:02x}")).collect();
            if r.get::<_, Option<String>>(3)?.as_ref() != Some(&hash) {
                wanted.push((r.get::<_, String>(0)?, text, hash));
            }
        }
    }
    let mut done = 0;
    for batch in wanted.chunks(BATCH) {
        let texts: Vec<String> = batch.iter().map(|(_, text, _)| text.clone()).collect();
        let vectors = client.embed(&texts).await?;
        let tx = db.transaction()?;
        for ((id, _, hash), vector) in batch.iter().zip(vectors) {
            let bytes: Vec<u8> = vector.iter().flat_map(|x| x.to_le_bytes()).collect();
            tx.execute(
                "INSERT OR REPLACE INTO vector VALUES (?1, ?2, ?3, ?4)",
                params![id, hash, model, bytes],
            )?;
        }
        tx.commit()?;
        done += batch.len();
        if done % (BATCH * 20) == 0 || done == wanted.len() {
            tracing::info!("{done} of {} companies done", wanted.len());
        }
    }
    Ok(done)
}

/// The vectors of one model by company id.
pub fn load(db: &Connection, model: &str) -> Result<HashMap<String, Vec<f32>>> {
    let mut query = db.prepare("SELECT company_id, vector FROM vector WHERE model = ?1")?;
    let rows = query.query_map([model], |r| {
        let bytes: Vec<u8> = r.get(1)?;
        let (numbers, _) = bytes.as_chunks::<4>();
        Ok((
            r.get(0)?,
            numbers.iter().map(|b| f32::from_le_bytes(*b)).collect(),
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The companies that say what a query means.
const EXAMPLES: usize = 10;

/// A search that looks twice. The companies found first show how such companies describe themselves, so the
/// second search is for a mix of the query and them. This helps because a thesis is a few words, often in
/// English, and the companies write whole sentences in Norwegian.
pub fn refine<'a>(query: &[f32], companies: impl Iterator<Item = &'a [f32]>) -> Vec<f32> {
    let mut closest: Vec<(f32, &[f32])> = companies.map(|c| (similarity(query, c), c)).collect();
    closest.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    let mut middle = vec![0.0; query.len()];
    for (_, company) in closest.iter().take(EXAMPLES) {
        middle.iter_mut().zip(*company).for_each(|(m, x)| *m += x);
    }
    let mixed = query.iter().zip(unit_length(middle)).map(|(q, m)| q + m);
    unit_length(mixed.collect())
}

/// Cosine similarity, because every vector has length 1.
pub fn similarity(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
