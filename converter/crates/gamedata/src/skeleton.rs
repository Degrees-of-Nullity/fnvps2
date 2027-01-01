//! The bones of a person or creature.

use crate::{Game, Transform};
use fnv_nif::scene::{scene_objects, Decoded, SceneObject};
use fnv_nif::NifFile;
use std::collections::{HashMap, HashSet, VecDeque};

pub struct Skeleton {
    pub names: Vec<String>,
    /// Always earlier in the list; only the first has none.
    pub parents: Vec<Option<usize>>,
    /// In the parent.
    pub locals: Vec<Transform>,
    /// In the actor's space, as the file holds them.
    pub bind: Vec<Transform>,
}

impl Skeleton {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }
}

impl Game {
    pub fn skeleton(&self, path: &str) -> Result<Skeleton, String> {
        let data = self.bytes(path)?;
        let file = NifFile::parse(&data, Some(&self.meshes)).map_err(|e| e.to_string())?;
        let objects = scene_objects(&file, &Decoded::new(&file, &data, &self.meshes));
        let nodes: HashMap<usize, &SceneObject> = objects.iter().filter(|o| o.is_node).map(|o| (o.block, o)).collect();
        let root = objects.iter().find(|o| o.is_node && o.parent.is_none()).ok_or("the skeleton has no nodes")?;
        let mut s = Skeleton { names: vec![], parents: vec![], locals: vec![], bind: vec![] };
        let mut next = VecDeque::from([(root.block, None)]);
        let mut seen = HashSet::new();
        while let Some((block, parent)) = next.pop_front() {
            let Some(o) = nodes.get(&block).filter(|_| seen.insert(block)) else { continue };
            // The root's own transform gives way to where the actor stands.
            let local = if parent.is_none() { Transform::IDENTITY } else { Transform::from_file(o.transform) };
            if !local.is_finite() {
                return Err("a bone of the skeleton is not a number".into());
            }
            let i = s.names.len();
            s.names.push(o.name.clone().unwrap_or_default());
            s.parents.push(parent);
            s.locals.push(local);
            s.bind.push(parent.map_or(local, |p: usize| s.bind[p].after(&local)));
            next.extend(o.children.iter().map(|&c| (c, Some(i))));
        }
        Ok(s)
    }
}
