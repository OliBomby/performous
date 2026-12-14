//! The active uniform block and each stack belong to the rendering window.
//! Nested views can replace the projection or multiply it in eye space.
use super::ffi::{Layer, Matrices, Matrix, Transforms};

impl Matrix {
    fn diagonal(values: [f32; 4]) -> Self {
        let mut matrix = Self::default();
        for (i, value) in values.into_iter().enumerate() {
            matrix.values[i * 5] = value;
        }
        matrix
    }

    pub(super) fn translation(x: f32, y: f32, z: f32) -> Self {
        let mut matrix = Self::diagonal([1.; 4]);
        matrix.values[12..15].copy_from_slice(&[x, y, z]);
        matrix
    }

    pub(super) fn product(&self, rhs: &Self) -> Self {
        let mut result = Self::default();
        let a = &self.values;
        let (columns, _) = result.values.as_chunks_mut::<4>();
        let (right, _) = rhs.values.as_chunks::<4>();
        for (column, b) in columns.iter_mut().zip(right) {
            for row in 0..4 {
                // Keep GLM's left-to-right additions, including the zero terms.
                column[row] =
                    a[row] * b[0] + a[row + 4] * b[1] + a[row + 8] * b[2] + a[row + 12] * b[3];
            }
        }
        result
    }
}

pub fn transforms() -> Transforms {
    let identity = Matrix::diagonal([1.; 4]);
    Transforms {
        current: Matrices {
            projection: identity,
            model_view: identity,
            normal: identity,
            color: identity,
        },
        projections: Vec::new(),
        models: Vec::new(),
        colors: Vec::new(),
    }
}

impl Transforms {
    pub fn push(&mut self, layer: Layer, transform: &Matrix) {
        let current = &mut self.current;
        match layer {
            Layer::Color => {
                self.colors.push(current.color);
                current.color = current.color.product(transform);
            }
            Layer::Projection => {
                self.projections.push(current.projection);
                current.projection = current.projection.product(transform);
            }
            Layer::Frustum => {
                self.projections.push(current.projection);
                current.projection = *transform;
            }
            _ => {
                self.models.push(current.model_view);
                current.model_view = current.model_view.product(transform);
                current.normal = current.model_view;
            }
        }
    }

    pub fn tint(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.push(Layer::Color, &Matrix::diagonal([a * r, a * g, a * b, a]));
    }

    pub fn pop(&mut self, layer: Layer) {
        let current = &mut self.current;
        match layer {
            Layer::Color => {
                if let Some(color) = self.colors.pop() {
                    current.color = color;
                }
            }
            Layer::Projection | Layer::Frustum => {
                if let Some(projection) = self.projections.pop() {
                    current.projection = projection;
                }
            }
            _ => {
                if let Some(model) = self.models.pop() {
                    current.model_view = model;
                    current.normal = model;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::projection;

    #[test]
    fn centered_frustum_matches_the_signed_zero_in_the_shader_buffer() {
        let centered = projection(0.75, 0., 0., 1.);
        assert_eq!(centered.values[9].to_bits(), 0);
    }

    #[test]
    fn interleaved_transforms_preserve_column_order_and_restore_independent_stacks() {
        let mut scene = transforms();
        let identity = scene.current.model_view.values;
        let mut translate = scene.current.model_view;
        translate.values[12] = 2.;
        translate.values[13] = -3.;
        let scale = Matrix::diagonal([2., 3., 1., 1.]);
        scene.push(Layer::Model, &scale);
        scene.push(Layer::Model, &translate);
        scene.tint(0.5, 0.25, 1., 0.5);
        let view = projection(0.75, 0.25, 0.1, 0.5);
        scene.push(Layer::Frustum, &view);
        scene.push(Layer::Projection, &translate);
        let nested = scene.current.projection;
        scene.push(Layer::Frustum, &scale);
        assert_eq!(scene.current.projection.values, scale.values);
        assert_eq!(&scene.current.model_view.values[12..], &[4., -9., 0., 1.]);
        assert_eq!(scene.current.normal.values, scene.current.model_view.values);
        assert_eq!(
            scene.current.color.values,
            Matrix::diagonal([0.25, 0.125, 0.5, 0.5]).values
        );
        scene.pop(Layer::Model);
        scene.pop(Layer::Color);
        assert_eq!(scene.current.model_view.values, scale.values);
        scene.pop(Layer::Frustum);
        assert_eq!(scene.current.projection.values, nested.values);
        scene.pop(Layer::Projection);
        assert_eq!(scene.current.projection.values, view.values);
        scene.pop(Layer::Frustum);
        scene.pop(Layer::Model);
        for matrix in [
            scene.current.projection,
            scene.current.model_view,
            scene.current.normal,
            scene.current.color,
        ] {
            assert_eq!(matrix.values, identity);
        }
    }
}
