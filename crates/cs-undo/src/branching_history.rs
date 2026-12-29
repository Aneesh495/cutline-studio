//! Non-linear branching undo/redo DAG preserving alternate edit histories and named snapshots.

use cs_core::{CutlineError, Result};
use cs_timeline::Project;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryNode {
    pub node_id: usize,
    pub parent_id: Option<usize>,
    pub children_ids: Vec<usize>,
    pub label: String,
    pub checkpoint_name: Option<String>,
    pub snapshot: Project,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchingHistoryTree {
    pub nodes: Vec<HistoryNode>,
    pub head_id: usize,
}

impl BranchingHistoryTree {
    pub fn new(initial_project: Project) -> Self {
        Self {
            nodes: vec![HistoryNode {
                node_id: 0,
                parent_id: None,
                children_ids: Vec::new(),
                label: "Initial Project".into(),
                checkpoint_name: Some("root".into()),
                snapshot: initial_project,
            }],
            head_id: 0,
        }
    }

    /// Push a new edit state as a child of the current head; previous sibling branches stay preserved.
    pub fn commit_state(&mut self, label: impl Into<String>, project: Project) -> usize {
        let new_id = self.nodes.len();
        let parent = self.head_id;
        self.nodes.push(HistoryNode {
            node_id: new_id,
            parent_id: Some(parent),
            children_ids: Vec::new(),
            label: label.into(),
            checkpoint_name: None,
            snapshot: project,
        });
        self.nodes[parent].children_ids.push(new_id);
        self.head_id = new_id;
        new_id
    }

    pub fn tag_current_checkpoint(&mut self, name: impl Into<String>) {
        if let Some(node) = self.nodes.get_mut(self.head_id) {
            node.checkpoint_name = Some(name.into());
        }
    }

    pub fn switch_head(&mut self, node_id: usize) -> Result<&Project> {
        if node_id >= self.nodes.len() {
            return Err(CutlineError::NotFound {
                entity: "HistoryNode".into(),
                id: node_id.to_string(),
            });
        }
        self.head_id = node_id;
        Ok(&self.nodes[node_id].snapshot)
    }

    pub fn step_back(&mut self) -> Result<&Project> {
        let parent = self.nodes[self.head_id].parent_id.ok_or_else(|| CutlineError::InvalidConfig {
            reason: "already at history tree root".into(),
        })?;
        self.head_id = parent;
        Ok(&self.nodes[parent].snapshot)
    }

    /// Walk lineage from root down to active `head_id`.
    pub fn active_lineage(&self) -> Vec<(usize, String)> {
        let mut chain = Vec::new();
        let mut cur = Some(self.head_id);
        while let Some(id) = cur {
            let n = &self.nodes[id];
            chain.push((n.node_id, n.label.clone()));
            cur = n.parent_id;
        }
        chain.reverse();
        chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cs_core::{Dimensions, Timebase};
    use cs_timeline::Sequence;

    #[test]
    fn branching_history_preserves_alternate_edit_forks() {
        let seq = Sequence::new("Main", Timebase::Fps24, Dimensions::HD_1080P).unwrap();
        let p0 = Project::new("CutA", seq).unwrap();
        let mut p1 = p0.clone();
        p1.name = "CutA_Trim1".into();
        let mut p2 = p0.clone();
        p2.name = "CutB_Alt".into();

        let mut tree = BranchingHistoryTree::new(p0);
        let b1 = tree.commit_state("Trim 1", p1);
        tree.step_back().unwrap();
        let b2 = tree.commit_state("Alt Cut B", p2);

        assert_ne!(b1, b2);
        assert_eq!(tree.nodes[0].children_ids, vec![b1, b2]);
        assert_eq!(tree.switch_head(b1).unwrap().name, "CutA_Trim1");
        assert_eq!(tree.switch_head(b2).unwrap().name, "CutB_Alt");
    }
}
