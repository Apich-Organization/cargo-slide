//! Catalog of built-in slide transitions and element step transitions.

/// Metadata definition for a built-in presentation transition animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionItem {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub badge: &'static str,
    pub desc: &'static str,
}

/// Complete catalog of official cargo-slide transitions.
pub const TRANSITIONS: &[TransitionItem] = &[
    TransitionItem {
        id: "cut",
        name: "Instant Cut",
        category: "Cuts & Fades",
        badge: "DEFAULT",
        desc: "Instant switch without animation. Recommended for clean, distraction-free presentations.",
    },
    TransitionItem {
        id: "fade",
        name: "Cross Dissolve",
        category: "Cuts & Fades",
        badge: "SMOOTH FADE",
        desc: "Silky 60 FPS alpha cross-fade dissolve between outgoing and incoming slides.",
    },
    TransitionItem {
        id: "particles",
        name: "Particle Dissolve",
        category: "Cuts & Fades",
        badge: "PARTICLES",
        desc: "Pixel-level sand disintegration particle scatter dissolve effect.",
    },
    TransitionItem {
        id: "slide-left",
        name: "Slide Left",
        category: "Directional Pushes",
        badge: "PUSH LEFT",
        desc: "Horizontal slide push translating outbound slide left while revealing inbound slide.",
    },
    TransitionItem {
        id: "slide-right",
        name: "Slide Right",
        category: "Directional Pushes",
        badge: "PUSH RIGHT",
        desc: "Horizontal slide push translating outbound slide right with smooth deceleration.",
    },
    TransitionItem {
        id: "slide-up",
        name: "Slide Up",
        category: "Directional Pushes",
        badge: "PUSH UP",
        desc: "Vertical upward slide push with physics-based cubic easing.",
    },
    TransitionItem {
        id: "slide-down",
        name: "Slide Down",
        category: "Directional Pushes",
        badge: "PUSH DOWN",
        desc: "Vertical downward slide push translation.",
    },
    TransitionItem {
        id: "zoom",
        name: "Zoom Wipe",
        category: "Wipes & Reveals",
        badge: "ZOOM",
        desc: "Radial scale expansion zoom reveal emanating smoothly from slide viewport center.",
    },
    TransitionItem {
        id: "iris",
        name: "Iris Aperture",
        category: "Wipes & Reveals",
        badge: "APERTURE",
        desc: "Circular camera lens aperture diaphragm opening reveal effect.",
    },
    TransitionItem {
        id: "wipe-left",
        name: "Wipe Left",
        category: "Wipes & Reveals",
        badge: "CURTAIN",
        desc: "Linear horizontal curtain sweep wipe moving from right to left.",
    },
    TransitionItem {
        id: "wipe-right",
        name: "Wipe Right",
        category: "Wipes & Reveals",
        badge: "CURTAIN",
        desc: "Linear horizontal curtain sweep wipe moving from left to right.",
    },
    TransitionItem {
        id: "glitch",
        name: "Cyber Glitch",
        category: "3D & Advanced FX",
        badge: "CHROMATIC",
        desc: "RGB chromatic aberration displacement with horizontal scanline interference.",
    },
    TransitionItem {
        id: "cube",
        name: "3D Cube Rotation",
        category: "3D & Advanced FX",
        badge: "PERSPECTIVE 3D",
        desc: "Perspective 3D geometric cube rotation transforming slide faces in real-time.",
    },
];

/// Element-level step transition effect catalog.
pub const ELEMENT_EFFECTS: &[(&str, &str, &str)] = &[
    ("fade-in", "Fade In", "Smooth opacity dissolve entrance"),
    ("slide-up", "Slide Up", "Translate upwards into view"),
    ("slide-down", "Slide Down", "Translate downwards into view"),
    (
        "slide-left",
        "Slide Left",
        "Push horizontally from right to left",
    ),
    (
        "slide-right",
        "Slide Right",
        "Push horizontally from left to right",
    ),
    ("zoom", "Zoom", "Scale expansion reveal from center"),
    (
        "glitch",
        "Cyber Glitch",
        "Digital chromatic displacement entrance",
    ),
    ("cube", "3D Cube", "3D perspective rotation entrance"),
    (
        "iris",
        "Iris Aperture",
        "Circular aperture expansion reveal",
    ),
    ("particles", "Particles", "Particle condensation reveal"),
    (
        "cut",
        "Instant Cut",
        "Instant appearance on step activation",
    ),
];

/// Look up a transition catalog item by id.
#[must_use]
pub fn find_transition(id: &str) -> Option<&'static TransitionItem> {
    TRANSITIONS.iter().find(|t| t.id == id)
}
