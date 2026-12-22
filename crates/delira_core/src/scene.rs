use crate::Transform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone)]
pub struct Node {
    pub local: Transform,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

#[derive(Debug)]
pub struct SceneGraph {
    nodes: Vec<Node>,
}

impl Default for SceneGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneGraph {
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                local: Transform::identity(),
                parent: None,
                children: Vec::new(),
            }],
        }
    }

    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn create_node(&mut self, parent: Option<NodeId>, local: Transform) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            local,
            parent,
            children: Vec::new(),
        });
        if let Some(p) = parent {
            self.nodes[p.0].children.push(id);
        }
        id
    }

    pub fn set_local(&mut self, id: NodeId, local: Transform) {
        self.nodes[id.0].local = local;
    }

    pub fn local(&self, id: NodeId) -> &Transform {
        &self.nodes[id.0].local
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id.0].children
    }

    pub fn world_transform(&self, id: NodeId) -> Transform {
        let mut result = self.nodes[id.0].local;
        let mut current = self.nodes[id.0].parent;
        while let Some(parent) = current {
            result = self.nodes[parent.0].local.compose(&result);
            current = self.nodes[parent.0].parent;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    #[test]
    fn world_transform_composes_hierarchy() {
        let mut graph = SceneGraph::new();
        let parent = graph.create_node(
            Some(graph.root()),
            Transform::from_translation(Vec3::new(10.0, 0.0, 0.0)),
        );
        let child = graph.create_node(
            Some(parent),
            Transform::new(
                Vec3::new(1.0, 0.0, 0.0),
                Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                Vec3::ONE,
            ),
        );
        let world = graph.world_transform(child);
        assert!(world.translation.abs_diff_eq(Vec3::new(11.0, 0.0, 0.0), 1e-5));
    }
}
