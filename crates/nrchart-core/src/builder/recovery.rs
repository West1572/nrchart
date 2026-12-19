//! Retain known fields when a caller cannot supply a complete declaration.
//! Each call adds [ErrorKind::Incomplete] so a partial drawing cannot succeed.
//! Replace that marker with the original input error when presenting results.
use super::*;

/// Subject of an incomplete position.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum Target {
    /// Failed placements do not reserve a body.
    Body(Body),
    /// Declared axis with no usable position.
    Axis(Axis),
    /// Declared cusp with no usable position.
    House(u8),
}

impl ChartBuilder {
    /// Collect local errors without inventing a referenceable ID for a missing header.
    pub fn unnamed_record(&mut self, at: Origin) -> &mut WheelBuilder {
        self.add_wheel(None, None, at, false)
    }

    /// Validate known references without reserving a layer or resolving its endpoints.
    pub fn incomplete_layer(
        &mut self,
        left: &str,
        right: Option<&str>,
        at: Origin,
    ) -> &mut LayerBuilder {
        self.add_layer(left, right, at, false)
    }
}

impl WheelBuilder {
    /// Check duplicate declarations and motion even when the position is unavailable.
    pub fn incomplete(&mut self, target: Target, retrograde: bool, at: Origin) -> &mut Self {
        self.scope.error(at, Part::Entity, ErrorKind::Incomplete);
        self.record(target, None, retrograde, at)
    }
}

impl LayerBuilder {
    /// Check available endpoints and policy without reserving a pair.
    pub fn incomplete_aspect(
        &mut self,
        from: Option<Body>,
        kind: Option<AspectKind>,
        to: Option<Body>,
        at: Origin,
    ) -> &mut Self {
        self.scope.error(at, Part::Entity, ErrorKind::Incomplete);
        self.record(from, kind, to, at, false)
    }
}

impl ChartBuilder {
    /// Reserve the key of a setting whose value could not be read.
    pub fn incomplete_setting(&mut self, key: Key, at: Origin) -> &mut Self {
        self.scope.key(key, at);
        self.scope.error(at, Part::Entity, ErrorKind::Incomplete);
        self
    }
}

impl WheelBuilder {
    /// Reserve the key of a setting whose value could not be read.
    pub fn incomplete_setting(&mut self, key: Key, at: Origin) -> &mut Self {
        self.scope.key(key, at);
        self.scope.error(at, Part::Entity, ErrorKind::Incomplete);
        self
    }
}

impl LayerBuilder {
    /// Reserve the key of a setting whose value could not be read.
    pub fn incomplete_setting(&mut self, key: Key, at: Origin) -> &mut Self {
        if key == Key::Mode {
            self.layer.mode = None
        }
        self.scope.key(key, at);
        self.scope.error(at, Part::Entity, ErrorKind::Incomplete);
        self
    }
}
