# Circuit Drift Labs branding

This project is part of the Circuit Drift Labs (CDL) repository collection.

- [CDL home](https://djshellshoxxx.github.io/circuitdriftlabs/)
- [Project index](https://djshellshoxxx.github.io/circuitdriftlabs/#projects)
- [Official local logo](branding/cdl-mark.svg)
- [Shared theme tokens and navigation styles](branding/cdl-theme.css)

Use the existing official waveform mark, copied unchanged from
[the CDL homepage asset](https://github.com/djshellshoxxx/circuitdriftlabs/blob/main/assets/mark.svg).
Keep the product's own name, feature descriptions, license and release status.

## Page requirements

Every user-facing page and shared application layout should display the official
CDL mark and a clearly named CDL home link. Use the shared layout so navigation
persists between routes. The public CDL index should link back to this repository
and its published site when available.

Keep logos, styles and fonts local. Do not add remote scripts, font imports,
analytics, automatic navigation, or background requests for branding. A homepage
link is activated only by the user. Use `rel="noopener noreferrer"` for external
links opened in a new tab. Preserve application security policies, accessible
light/contrast modes, product controls and offline behavior.

Security-sensitive applications may require their established external-link
adapter or exit flow; do not weaken a content security policy or remote-resource
restriction to add a brand link. Keep generated pages synchronized through their
source templates and build process.

## Shared theme

| Role | Color |
| --- | --- |
| Background | `#0E1116` |
| Panel | `#171B22` |
| Border | `#2A303A` |
| Primary accent | `#E8532A` |
| Secondary accent | `#4FB6C4` |
| Text | `#E6E8EC` |
| Muted text | `#8A929E` |
| Success | `#7BC96F` |
| Warning | `#F2C14E` |

Use locally available Inter/Space Grotesk with system sans-serif fallbacks.
Native UIs map these tokens to their existing theme implementation; a CSS file
alone is not a native UI integration. Maintain readable contrast and keyboard
focus indicators. Retain functional meter, warning and status colors.
