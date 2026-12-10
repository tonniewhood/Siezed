use crate::{
    canvas::{BlendMode, Canvas},
    image::{
        Image,
        interpolate::{InterpolationType, ViewOptions, interpolate, rotated_size},
    },
};

pub struct ImageView {
    image: Option<Image>,
    canvas: Canvas,
    options: ViewOptions,
    locked_aspect: bool,
}

impl ImageView {
    pub fn new(
        pos_x: i32,
        pos_y: i32,
        locked_aspect: Option<bool>,
        blend: Option<BlendMode>,
    ) -> ImageView {
        ImageView {
            image: None,
            canvas: Canvas::new(pos_x, pos_y, 0, 0, blend.unwrap_or(BlendMode::Opaque)),
            options: ViewOptions::default(),
            locked_aspect: locked_aspect.unwrap_or(true),
        }
    }

    pub fn with_img(mut self, img: Image) -> ImageView {
        self.image = Some(img);
        self
    }

    pub fn set_img(&mut self, img: Image) {
        self.image = Some(img);
    }

    pub fn img_ref(&self) -> &Option<Image> {
        &self.image
    }

    pub fn img_mut(&mut self) -> &mut Option<Image> {
        &mut self.image
    }

    pub fn img_size(&self) -> anyhow::Result<(u32, u32)> {
        let Some(image) = self.image.as_ref() else {
            anyhow::bail!("No image to check size of")
        };

        Ok(image.get_size())
    }

    /// Resizes the canvas to fit within `max_width` x `max_height` (keeping the
    /// image's aspect ratio if locked) and resamples the image into it
    pub fn rebuild(
        &mut self,
        max_width: usize,
        max_height: usize,
        interpolation_type: InterpolationType,
    ) -> anyhow::Result<()> {
        let Some(image) = self.image.as_ref() else {
            anyhow::bail!("No image to rebuild with")
        };

        let (effective_width, effective_height) = rotated_size(image, self.options.rotation);
        if effective_width == 0 || effective_height == 0 {
            return Ok(());
        }

        let (dst_w, dst_h) = if self.locked_aspect {
            let scale = (max_width as f32 / effective_width as f32)
                .min(max_height as f32 / effective_height as f32);
            (
                (effective_width as f32 * scale).round() as usize,
                (effective_height as f32 * scale).round() as usize,
            )
        } else {
            (max_width, max_height)
        };

        self.canvas.resize(dst_w, dst_h);
        // Center the image in the available area
        self.canvas.set_position(
            (max_width.saturating_sub(dst_w) / 2) as i32,
            (max_height.saturating_sub(dst_h) / 2) as i32,
        );

        // `image` and `canvas` are separate fields, so borrowing one immutably
        // and the other mutably at the same time is allowed
        interpolate(
            image,
            self.canvas.buffer_mut(),
            &self.options,
            interpolation_type,
        )
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn canvas_mut(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    pub fn rotate(&mut self, degrees: i16) {
        self.options.rotation = (self.options.rotation + degrees).rem_euclid(360);
    }

    pub fn toggle_grayscale(&mut self) {
        self.options.grayscale = !self.options.grayscale;
    }

    pub fn toggle_inverted(&mut self) {
        self.options.inverted = !self.options.inverted;
    }

    pub fn toggle_locked_aspect(&mut self) {
        self.locked_aspect = !self.locked_aspect;
    }

    pub fn rotation(&self) -> i16 {
        self.options.rotation
    }

    pub fn grayscale(&self) -> bool {
        self.options.grayscale
    }

    pub fn inverted(&self) -> bool {
        self.options.inverted
    }

    pub fn locked_aspect(&self) -> bool {
        self.locked_aspect
    }

    pub fn view_options(&self) -> &ViewOptions {
        &self.options
    }

    pub fn view_options_mut(&mut self) -> &mut ViewOptions {
        &mut self.options
    }
}
