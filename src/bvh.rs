use glam::Vec3;

// Axis-aligned bounding box: the smallest box (with sides parallel to the
// x, y, z axes) that contains something.
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    // An "empty" box that grows to fit whatever is added to it
    pub fn empty() -> Self {
        Aabb { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) }
    }

    pub fn from_points(points: &[Vec3]) -> Self {
        let mut b = Aabb::empty();
        for &p in points {
            b.min = b.min.min(p);
            b.max = b.max.max(p);
        }
        b
    }

    pub fn union(self, other: Aabb) -> Aabb {
        Aabb { min: self.min.min(other.min), max: self.max.max(other.max) }
    }

    pub fn center(&self) -> Vec3 {
        0.5 * (self.min + self.max)
    }

    // Slab test: the ray is inside the box between where it crosses the x, y and
    // z "slabs". It hits the box if the three intervals overlap within [t_min, t_max].
    // inv_dir = 1 / direction, computed once per ray.
    pub fn hit(&self, origin: Vec3, inv_dir: Vec3, t_min: f32, t_max: f32) -> bool {
        let t1 = (self.min - origin) * inv_dir;
        let t2 = (self.max - origin) * inv_dir;
        let near = t1.min(t2).max_element().max(t_min);
        let far = t1.max(t2).min_element().min(t_max);
        near <= far
    }
}

// Leaves hold at most this many items
const LEAF_SIZE: usize = 4;

struct Node {
    bbox: Aabb,
    // Leaf: items[start .. start + count]. Inner node (count == 0): the children
    // are nodes[start] and nodes[start + 1].
    start: usize,
    count: usize,
}

// Bounding volume hierarchy: a tree of boxes. The root box contains everything;
// each node's box is split into two smaller boxes, down to leaves of a few items.
// A ray that misses a box skips everything inside it.
pub struct Bvh {
    nodes: Vec<Node>,
    items: Vec<usize>, // item indices (e.g. triangle numbers), grouped by leaf
}

impl Bvh {
    // Build from one bounding box per item (item i has box boxes[i]).
    pub fn build(boxes: &[Aabb]) -> Bvh {
        let mut bvh = Bvh { nodes: Vec::new(), items: (0..boxes.len()).collect() };
        let centers: Vec<Vec3> = boxes.iter().map(|b| b.center()).collect();
        bvh.nodes.push(Node { bbox: Aabb::empty(), start: 0, count: 0 }); // root placeholder
        if !boxes.is_empty() {
            bvh.build_node(0, 0, boxes.len(), boxes, &centers);
        }
        bvh
    }

    // Fill in nodes[node] to cover items[start..end], splitting it if it's too big.
    fn build_node(&mut self, node: usize, start: usize, end: usize, boxes: &[Aabb], centers: &[Vec3]) {
        let mut bbox = Aabb::empty();
        for &i in &self.items[start..end] {
            bbox = bbox.union(boxes[i]);
        }
        self.nodes[node].bbox = bbox;

        let count = end - start;
        if count <= LEAF_SIZE {
            self.nodes[node].start = start;
            self.nodes[node].count = count;
            return;
        }

        // Split along the box's longest side, at the median item center:
        // half the items go to each child.
        let size = bbox.max - bbox.min;
        let axis = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
        let mid = start + count / 2;
        self.items[start..end].select_nth_unstable_by(count / 2, |&a, &b| {
            centers[a][axis].total_cmp(&centers[b][axis])
        });

        let left = self.nodes.len();
        self.nodes.push(Node { bbox: Aabb::empty(), start: 0, count: 0 });
        self.nodes.push(Node { bbox: Aabb::empty(), start: 0, count: 0 });
        self.nodes[node].start = left;
        self.nodes[node].count = 0;
        self.build_node(left, start, mid, boxes, centers);
        self.build_node(left + 1, mid, end, boxes, centers);
    }

    // Finds the closest hit along the ray. `hit_item(i, t_max)` tests item i and
    // returns its t if it's hit closer than t_max; the caller remembers whatever
    // else it needs about that hit. Returns the closest t found, if any.
    pub fn closest_hit(
        &self,
        origin: Vec3,
        direction: Vec3,
        t_min: f32,
        t_max: f32,
        mut hit_item: impl FnMut(usize, f32) -> Option<f32>,
    ) -> Option<f32> {
        if self.items.is_empty() {
            return None;
        }
        let inv_dir = direction.recip();
        let mut closest = t_max;
        let mut found = false;

        // Nodes still to visit (a stack instead of recursion). A fixed-size array
        // instead of a Vec: no memory allocation on every ray. The tree is
        // balanced (median splits), so it is only ~log2(items) deep and 64 slots
        // are far more than any mesh needs.
        let mut stack = [0usize; 64];
        let mut top = 1; // stack[0] = root
        while top > 0 {
            top -= 1;
            let index = stack[top];
            let node = &self.nodes[index];
            if !node.bbox.hit(origin, inv_dir, t_min, closest) {
                continue; // missed this box: skip everything in it
            }
            if node.count > 0 {
                for &item in &self.items[node.start..node.start + node.count] {
                    if let Some(t) = hit_item(item, closest) {
                        closest = t;
                        found = true;
                    }
                }
            } else {
                stack[top] = node.start;
                stack[top + 1] = node.start + 1;
                top += 2;
            }
        }
        if found { Some(closest) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_hit_and_miss() {
        let b = Aabb::from_points(&[Vec3::splat(-1.0), Vec3::splat(1.0)]);
        let inv = |d: Vec3| d.recip();
        assert!(b.hit(Vec3::new(0.0, 0.0, 5.0), inv(-Vec3::Z), 0.0, f32::INFINITY));
        assert!(!b.hit(Vec3::new(3.0, 0.0, 5.0), inv(-Vec3::Z), 0.0, f32::INFINITY)); // beside it
        assert!(!b.hit(Vec3::new(0.0, 0.0, 5.0), inv(Vec3::Z), 0.0, f32::INFINITY));  // pointing away
        assert!(!b.hit(Vec3::new(0.0, 0.0, 5.0), inv(-Vec3::Z), 0.0, 2.0));           // too short
    }
}
