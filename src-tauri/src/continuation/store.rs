use super::model::{Entry, Plan};
use std::path::{Path, PathBuf};
use tokio::fs;

pub struct Checkpoint(pub PathBuf);

impl Checkpoint {
    pub async fn read(&self) -> Option<Plan> {
        let bytes = match fs::read(self.0.join("playback.json")).await {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                eprintln!("WARN reading playback checkpoint: {e}");
                return None;
            }
        };
        match serde_json::from_slice::<Plan>(&bytes) {
            Ok(plan) if plan.queue.validate() => Some(plan),
            Err(e) => {
                eprintln!("WARN decoding playback checkpoint: {e}");
                None
            }
            _ => {
                eprintln!("WARN invalid queue checkpoint");
                None
            }
        }
    }

    pub async fn save(&self, plan: &mut Plan) -> std::io::Result<()> {
        // Keep only recent advances in memory during long screen-off sessions.
        while plan.queue.past.len() > 192 {
            let entries = &plan.queue.past[..128];
            let bytes = serde_json::to_vec(entries)?;
            let page = format!("{:x}", md5::compute(&bytes));
            write(&self.0.join(format!("past-{page}")), bytes).await?;
            plan.pages.push(page);
            plan.queue.past.drain(..128);
        }
        write(&self.0.join("playback.json"), serde_json::to_vec(plan)?).await
    }

    pub async fn past(&self, plan: &Plan) -> std::io::Result<Vec<Entry>> {
        let mut entries = vec![];
        for page in &plan.pages {
            if page.len() != 32 || !page.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            let bytes = fs::read(self.0.join(format!("past-{page}"))).await?;
            entries.extend(serde_json::from_slice::<Vec<Entry>>(&bytes)?);
        }
        entries.extend_from_slice(&plan.queue.past);
        Ok(entries)
    }

    pub async fn prune(&self, old: &[String], plan: &Plan) -> std::io::Result<()> {
        for page in old {
            if !plan.pages.contains(page)
                && page.len() == 32
                && page.bytes().all(|c| c.is_ascii_hexdigit())
            {
                fs::remove_file(self.0.join(format!("past-{page}"))).await?;
            }
        }
        Ok(())
    }
}
async fn write(path: &Path, bytes: Vec<u8>) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    fs::write(&temp, bytes).await?;
    fs::rename(temp, path).await
}
