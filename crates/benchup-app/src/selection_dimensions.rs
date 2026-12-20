//! Design viewport measurements derived from the selection and kept out of the model.
use super::*;
use benchup_core::{CameraView, Dimension, DimensionAnchor, DisplaySettings};
use glam::DMat3;

// Bound viewport work and label density for box selections and complex outlines.
const MAX_DIMENSIONS: usize = 32;
const OFFSET_POINTS: f64 = 30.;

#[derive(Default)]
pub(super) struct Cache {
    revision: Option<u64>,
    selected: Vec<u64>,
    geometry: Vec<(u64, Geometry)>,
}

enum Geometry {
    Span {
        points: [DVec3; 2],
        away_from: Option<DVec3>,
    },
    Part {
        low: DVec3,
        high: DVec3,
        basis: DMat3,
    },
}

pub(super) struct Annotation {
    pub points: [DVec3; 4],
    pub midpoint: DVec2,
    pub anchor: DVec3,
    pub tick: DVec2,
    pub length: f64,
}

impl Cache {
    fn update(&mut self, model: &Model, revision: u64, selected: &BTreeSet<u64>) {
        let ids = || selected.iter().copied().take(MAX_DIMENSIONS);
        if self.revision == Some(revision) && self.selected.iter().copied().eq(ids()) {
            return;
        }
        self.revision = Some(revision);
        self.selected.clear();
        self.selected.extend(ids());
        self.geometry.clear();
        let mut sides = BTreeSet::new();
        for id in self.selected.iter().copied() {
            if self.geometry.len() == MAX_DIMENSIONS {
                break;
            }
            if let Some(object) = model.objects.get(&id) {
                let basis = sidebar::part_basis(object);
                let inverse = basis.inverse();
                let mut points = model
                    .selection_vertices(&BTreeSet::from([id]))
                    .into_iter()
                    .map(|vertex| inverse * model.vertices[&vertex].position);
                if let Some(first) = points.next() {
                    let (low, high) =
                        points.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
                    self.geometry
                        .push((id, Geometry::Part { low, high, basis }));
                }
            } else if let Some(face) = model.faces.get(&id) {
                for (index, ring) in std::iter::once(&face.vertices)
                    .chain(&face.holes)
                    .enumerate()
                {
                    let center = ring
                        .iter()
                        .map(|v| model.vertices[v].position)
                        .sum::<DVec3>()
                        / ring.len().max(1) as f64;
                    for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                        if self.geometry.len() == MAX_DIMENSIONS {
                            break;
                        }
                        if sides.insert((a.min(b), a.max(b))) {
                            let points = [a, b].map(|vertex| model.vertices[&vertex].position);
                            let away_from = if index == 0 {
                                center
                            } else {
                                points[0] + points[1] - center
                            };
                            self.geometry.push((
                                id,
                                Geometry::Span {
                                    points,
                                    away_from: Some(away_from),
                                },
                            ));
                        }
                    }
                    if self.geometry.len() == MAX_DIMENSIONS {
                        break;
                    }
                }
            } else if let Some(edge) = model.edges.get(&id) {
                let (a, b) = (edge.a, edge.b);
                if sides.insert((a.min(b), a.max(b))) {
                    let (a, b) = model.points(edge);
                    self.geometry.push((
                        id,
                        Geometry::Span {
                            points: [a, b],
                            away_from: None,
                        },
                    ));
                }
            }
        }
    }

    pub(super) fn layout(
        &mut self,
        model: &Model,
        revision: u64,
        selected: &BTreeSet<u64>,
        entities: &renderer::EntityCache,
        display: &DisplaySettings,
        camera: &Camera,
        view: &CameraView,
    ) -> Vec<Annotation> {
        self.update(model, revision, selected);
        let mut annotations = Vec::new();
        for (id, geometry) in &self.geometry {
            if !entities.get(*id).displayed(display) {
                continue;
            }
            let mut add = |points, away_from| {
                if annotations.len() < MAX_DIMENSIONS
                    && let Some(annotation) = layout_span(model, camera, view, points, away_from)
                {
                    annotations.push(annotation);
                }
            };
            match *geometry {
                Geometry::Span { points, away_from } => add(points, away_from),
                Geometry::Part { low, high, basis } => {
                    let center = basis * ((low + high) * 0.5);
                    let toward_eye = basis.inverse() * camera.toward_eye(center);
                    let corner = DVec3::select(toward_eye.cmpge(DVec3::ZERO), high, low);
                    for axis in 0..3 {
                        let mut end = corner;
                        end[axis] = if toward_eye[axis] >= 0. {
                            low[axis]
                        } else {
                            high[axis]
                        };
                        add([basis * corner, basis * end], Some(center));
                    }
                }
            }
        }
        annotations
    }
}

fn layout_span(
    model: &Model,
    camera: &Camera,
    view: &CameraView,
    [a, b]: [DVec3; 2],
    away_from: Option<DVec3>,
) -> Option<Annotation> {
    let length = a.distance(b);
    if length <= 1e-7 {
        return None;
    }
    let (start, end) = (view.project(a)?, view.project(b)?);
    if start.distance_squared(end) < 4. {
        return None;
    }
    let direction = (end - start).normalize();
    let mut outward = DVec2::new(direction.y, -direction.x);
    let center = (a + b) * 0.5;
    let screen_center = view.project(center)?;
    let side = away_from
        .and_then(|point| view.project(point))
        .map_or(0., |inside| outward.dot(screen_center - inside));
    if side < -1e-4
        || (side.abs() <= 1e-4 && (outward.y > 0. || (outward.y.abs() < 1e-4 && outward.x < 0.)))
    {
        outward = -outward;
    }
    // Offset in world space so both extension lines have the same vector.
    // Use a small, screen-sized offset even when zoomed far out.
    let forward = (camera.target - camera.eye()).normalize();
    let ray = view.ray(screen_center + outward * OFFSET_POINTS);
    let denominator = ray.direction.dot(forward);
    if denominator.abs() < 1e-8 {
        return None;
    }
    let depth = (center - ray.origin).dot(forward) / denominator;
    let offset_end = ray.origin + ray.direction * depth;
    let anchor = |point| DimensionAnchor {
        point,
        weights: vec![],
    };
    let dimension = Dimension {
        id: 0,
        start: anchor(a),
        end: anchor(b),
        offset: offset_end - center,
        axis: None,
        plane: None,
        vertex: None,
    };
    let points = dimension.layout(model);
    let (midpoint, anchor, tick) = measurement_tools::linear_dimension_label(view, points)?;
    Some(Annotation {
        points,
        midpoint,
        anchor,
        tick,
        length,
    })
}
