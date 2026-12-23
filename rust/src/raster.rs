//! Rendu d'egui sur le processeur, sans pilote graphique.
//!
//! Un contexte OpenGL ou Direct3D ajoute des dizaines de Mo au processus. Ici la
//! fenêtre est dessinée par bandes de 64 lignes dans un seul petit tampon, et une
//! bande n'est redessinée que si son contenu a changé.

use egui::epaint::{ImageData, Primitive, textures::TexturesDelta};
use egui::{ClippedPrimitive, Color32, TextureId};
use std::collections::HashMap;

const BAND: usize = 64;

struct Texture {
    width: usize,
    height: usize,
    /// Le texte n'a besoin que de sa couverture : 1 octet par point au lieu de 4.
    alpha: Vec<u8>,
    /// Rempli seulement si des emojis en couleur apparaissent.
    color: Option<Vec<u32>>,
}

/// Couleur prémultipliée au format 0xAARRGGBB.
#[inline]
fn pack(color: Color32) -> u32 {
    let [r, g, b, a] = color.to_array();
    u32::from_be_bytes([a, r, g, b])
}

/// Multiplie les quatre canaux par `by / 255`, avec arrondi.
#[inline]
fn scale(color: u32, by: u32) -> u32 {
    let lane = |v: u32| {
        let v = v * by + 0x0080_0080;
        ((v + ((v >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff
    };
    lane(color & 0x00ff_00ff) | (lane((color >> 8) & 0x00ff_00ff) << 8)
}

#[inline]
fn blend(dst: &mut u32, src: u32) {
    match src >> 24 {
        0 if src == 0 => {}
        255 => *dst = src & 0x00ff_ffff,
        alpha => *dst = (src & 0x00ff_ffff) + scale(*dst, 255 - alpha),
    }
}

fn modulate(texel: u32, color: u32) -> u32 {
    let mut out = 0;
    for shift in [0, 8, 16, 24] {
        let product = ((texel >> shift) & 255) * ((color >> shift) & 255) + 127;
        out |= (product / 255) << shift;
    }
    out
}

impl Texture {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, alpha: vec![0; width * height], color: None }
    }

    fn write(&mut self, x: usize, y: usize, width: usize, pixels: &[Color32]) {
        if self.color.is_none() && pixels.iter().any(|p| p.r() != p.a() || p.g() != p.a() || p.b() != p.a()) {
            self.color = Some(self.alpha.iter().map(|&a| u32::from(a) * 0x0101_0101).collect());
            self.alpha = Vec::new();
        }
        for (row, line) in pixels.chunks_exact(width).enumerate() {
            let start = (y + row) * self.width + x;
            match &mut self.color {
                Some(color) => color[start..start + width].iter_mut().zip(line).for_each(|(to, from)| *to = pack(*from)),
                None => self.alpha[start..start + width].iter_mut().zip(line).for_each(|(to, from)| *to = from.a()),
            }
        }
    }

    /// Texel teinté par `color`.
    #[inline]
    fn tinted(&self, index: usize, color: u32) -> u32 {
        match &self.color {
            None => match self.alpha[index] {
                0 => 0,
                255 => color,
                alpha => scale(color, alpha.into()),
            },
            Some(texels) => modulate(texels[index], color),
        }
    }

    fn bilinear(&self, u: f32, v: f32, color: u32) -> u32 {
        let x = (u - 0.5).clamp(0.0, self.width as f32 - 1.0);
        let y = (v - 0.5).clamp(0.0, self.height as f32 - 1.0);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let fx = ((x - x0 as f32) * 255.0) as u32;
        let fy = ((y - y0 as f32) * 255.0) as u32;
        let mix = |a: u32, b: u32, t: u32| scale(a, 255 - t).wrapping_add(scale(b, t));
        let at = |x: usize, y: usize| match &self.color {
            None => u32::from(self.alpha[y * self.width + x]) * 0x0101_0101,
            Some(texels) => texels[y * self.width + x],
        };
        let texel = mix(mix(at(x0, y0), at(x1, y0), fx), mix(at(x0, y1), at(x1, y1), fx), fy);
        modulate(texel, color)
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    x: f32,
    y: f32,
    /// Position dans la texture, en texels.
    u: f32,
    v: f32,
    color: u32,
}

#[derive(Clone, Copy)]
struct Clip {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

/// Premier pixel dont le centre est à droite (ou en dessous) de `edge`.
#[inline]
fn first(edge: f32) -> i32 {
    (edge - 0.5).ceil() as i32
}

struct Band<'a> {
    pixels: &'a mut [u32],
    width: usize,
    top: i32,
}

impl Band<'_> {
    #[inline]
    fn row(&mut self, y: i32, x0: i32, x1: i32) -> &mut [u32] {
        let start = (y - self.top) as usize * self.width;
        &mut self.pixels[start + x0 as usize..start + x1 as usize]
    }

    /// Rectangle droit de couleur unie : tous les caractères et la plupart des fonds.
    fn rect(&mut self, clip: Clip, a: Vertex, d: Vertex, texture: &Texture) {
        let (x0, x1) = (first(a.x).max(clip.x0), first(d.x).min(clip.x1));
        let (y0, y1) = (first(a.y).max(clip.y0), first(d.y).min(clip.y1));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        if a.u == d.u && a.v == d.v {
            let color = texture.bilinear(a.u, a.v, a.color);
            for y in y0..y1 {
                self.row(y, x0, x1).iter_mut().for_each(|dst| blend(dst, color));
            }
            return;
        }
        let du = (d.u - a.u) / (d.x - a.x);
        let dv = (d.v - a.v) / (d.y - a.y);
        let u0 = a.u + (x0 as f32 + 0.5 - a.x) * du;
        let exact = (du - 1.0).abs() < 1e-3 && (dv - 1.0).abs() < 1e-3 && (u0.fract() - 0.5).abs() < 0.02;
        for y in y0..y1 {
            let v = a.v + (y as f32 + 0.5 - a.y) * dv;
            let row = self.row(y, x0, x1);
            if exact && (v.fract() - 0.5).abs() < 0.02 {
                let start = v as usize * texture.width + u0 as usize;
                for (i, dst) in row.iter_mut().enumerate() {
                    blend(dst, texture.tinted(start + i, a.color));
                }
            } else {
                for (i, dst) in row.iter_mut().enumerate() {
                    blend(dst, texture.bilinear(u0 + i as f32 * du, v, a.color));
                }
            }
        }
    }

    fn triangle(&mut self, clip: Clip, mut t: [Vertex; 3], texture: &Texture) {
        // Ordre canonique : deux triangles voisins calculent exactement la même arête,
        // donc ni trou ni recouvrement entre eux.
        t.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal));
        let [a, b, c] = t;
        let (y0, y1) = (first(a.y).max(clip.y0), first(c.y).min(clip.y1));
        let det = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if y0 >= y1 || det == 0.0 || !det.is_finite() {
            return;
        }
        let flat_uv = a.u == b.u && a.u == c.u && a.v == b.v && a.v == c.v;
        let flat_color = a.color == b.color && a.color == c.color;
        let plane = |fa: f32, fb: f32, fc: f32| {
            let dx = ((fb - fa) * (c.y - a.y) - (fc - fa) * (b.y - a.y)) / det;
            let dy = ((fc - fa) * (b.x - a.x) - (fb - fa) * (c.x - a.x)) / det;
            (fa, dx, dy)
        };
        let channel = |color: u32, shift: u32| ((color >> shift) & 255) as f32;
        let edge = |p: Vertex, q: Vertex, y: f32| p.x + (y - p.y) * ((q.x - p.x) / (q.y - p.y));

        for y in y0..y1 {
            let py = y as f32 + 0.5;
            let long = edge(a, c, py);
            let short = if py < b.y { edge(a, b, py) } else { edge(b, c, py) };
            let x0 = first(long.min(short)).max(clip.x0);
            let x1 = first(long.max(short)).min(clip.x1);
            if x0 >= x1 {
                continue;
            }
            let row = self.row(y, x0, x1);
            let start = |(f, dx, dy): (f32, f32, f32)| (f + (x0 as f32 + 0.5 - a.x) * dx + (py - a.y) * dy, dx);
            if flat_uv && flat_color {
                let color = texture.bilinear(a.u, a.v, a.color);
                row.iter_mut().for_each(|dst| blend(dst, color));
            } else if flat_uv {
                let mut lanes = [24, 16, 8, 0]
                    .map(|shift| start(plane(channel(a.color, shift), channel(b.color, shift), channel(c.color, shift))));
                for dst in row {
                    let alpha = lanes[0].0.clamp(0.0, 255.0) + 0.5;
                    let color = lanes.iter().fold(0, |color, lane| (color << 8) | lane.0.clamp(0.0, alpha) as u32);
                    blend(dst, color);
                    lanes.iter_mut().for_each(|lane| lane.0 += lane.1);
                }
            } else {
                // Texte en italique : quadrilatère penché, couleur unie.
                let (mut u, du) = start(plane(a.u, b.u, c.u));
                let (mut v, dv) = start(plane(a.v, b.v, c.v));
                for dst in row {
                    blend(dst, texture.bilinear(u, v, a.color));
                    u += du;
                    v += dv;
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Raster {
    textures: HashMap<TextureId, Texture>,
    /// Empreinte du contenu de chaque bande à la dernière image.
    drawn: Vec<u64>,
    size: (usize, usize),
}

impl Raster {
    pub fn update(&mut self, delta: &TexturesDelta) {
        for (id, images) in &delta.set {
            for image in images {
                let ImageData::Color(pixels) = &image.image;
                let [width, height] = pixels.resolution();
                if width == 0 || height == 0 {
                    continue;
                }
                let [x, y] = image.pos.unwrap_or_else(|| {
                    self.textures.insert(*id, Texture::new(width, height));
                    self.drawn.clear();
                    [0, 0]
                });
                if let Some(texture) = self.textures.get_mut(id) {
                    texture.write(x, y, width, pixels.pixels());
                }
            }
        }
    }

    pub fn free(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    /// Oublie ce qui est à l'écran : la prochaine image sera complète.
    pub fn invalidate(&mut self) {
        self.drawn.clear();
    }

    /// Dessine les bandes modifiées et les donne une par une à `present(haut, lignes, pixels)`.
    pub fn paint(
        &mut self,
        primitives: &[ClippedPrimitive],
        scale: f32,
        size: (usize, usize),
        background: Color32,
        mut present: impl FnMut(usize, usize, &[u32]),
    ) {
        let (width, height) = size;
        if width == 0 || height == 0 {
            return;
        }
        let count = height.div_ceil(BAND);
        if self.size != size || self.drawn.len() != count {
            self.size = size;
            self.drawn = vec![0; count];
        }

        let mut hashes = vec![0x9e37_79b9_7f4a_7c15_u64 ^ u64::from(pack(background)); count];
        let items: Vec<_> = primitives
            .iter()
            .filter_map(|item| {
                let Primitive::Mesh(mesh) = &item.primitive else { return None };
                let texture = self.textures.get(&mesh.texture_id)?;
                let rect = item.clip_rect;
                let clip = Clip {
                    x0: ((rect.min.x * scale).round() as i32).clamp(0, width as i32),
                    y0: ((rect.min.y * scale).round() as i32).clamp(0, height as i32),
                    x1: ((rect.max.x * scale).round() as i32).clamp(0, width as i32),
                    y1: ((rect.max.y * scale).round() as i32).clamp(0, height as i32),
                };
                (clip.x0 < clip.x1 && clip.y0 < clip.y1).then_some((clip, mesh, texture))
            })
            .collect();

        for (clip, mesh, _) in &items {
            let seed = mix(mix(clip.x0 as u64, clip.x1 as u64), mix(clip.y0 as u64, clip.y1 as u64));
            for triangle in mesh.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| &mesh.vertices[triangle[i] as usize]);
                let top = v[0].pos.y.min(v[1].pos.y).min(v[2].pos.y) * scale;
                let bottom = v[0].pos.y.max(v[1].pos.y).max(v[2].pos.y) * scale;
                let (y0, y1) = (first(top).max(clip.y0), first(bottom).min(clip.y1));
                if y0 >= y1 {
                    continue;
                }
                let hash = v.iter().fold(seed, |hash, v| {
                    let pos = u64::from(v.pos.x.to_bits()) << 32 | u64::from(v.pos.y.to_bits());
                    let uv = u64::from(v.uv.x.to_bits()) << 32 | u64::from(v.uv.y.to_bits());
                    mix(mix(mix(hash, pos), uv), pack(v.color).into())
                });
                for band in &mut hashes[y0 as usize / BAND..=(y1 as usize - 1) / BAND] {
                    *band = mix(*band, hash);
                }
            }
        }

        let mut pixels = Vec::new();
        for (index, hash) in hashes.into_iter().enumerate() {
            // 0 est réservé à « jamais dessiné ».
            let hash = hash.max(1);
            if self.drawn[index] == hash {
                continue;
            }
            self.drawn[index] = hash;
            let top = index * BAND;
            let rows = BAND.min(height - top);
            pixels.clear();
            pixels.resize(width * rows, pack(background) & 0x00ff_ffff);
            let mut band = Band { pixels: &mut pixels, width, top: top as i32 };
            for (clip, mesh, texture) in &items {
                let clip = Clip { y0: clip.y0.max(top as i32), y1: clip.y1.min((top + rows) as i32), ..*clip };
                if clip.y0 < clip.y1 {
                    draw(&mut band, clip, mesh, texture, scale);
                }
            }
            present(top, rows, &pixels);
        }
    }
}

fn draw(band: &mut Band, clip: Clip, mesh: &egui::Mesh, texture: &Texture, scale: f32) {
    let vertex = |index: u32| {
        let v = &mesh.vertices[index as usize];
        Vertex {
            x: v.pos.x * scale,
            y: v.pos.y * scale,
            u: v.uv.x * texture.width as f32,
            v: v.uv.y * texture.height as f32,
            color: pack(v.color),
        }
    };
    let (top, bottom) = (clip.y0 as f32, clip.y1 as f32);
    let mut rest = mesh.indices.as_slice();
    while let [i, j, k, tail @ ..] = rest {
        rest = tail;
        let (a, b, c) = (vertex(*i), vertex(*j), vertex(*k));
        // egui écrit un rectangle comme deux triangles (a,b,c) (c,b,d).
        if let [m, n, o, after @ ..] = tail
            && (m, n) == (k, j)
            && a.x == c.x
            && a.y == b.y
            && a.color == b.color
            && a.color == c.color
        {
            let d = vertex(*o);
            if d.x == b.x && d.y == c.y && d.color == a.color && a.u == c.u && a.v == b.v && a.x <= d.x && a.y <= d.y {
                rest = after;
                if d.y > top && a.y < bottom {
                    band.rect(clip, a, d, texture);
                }
                continue;
            }
        }
        if a.y.max(b.y).max(c.y) > top && a.y.min(b.y).min(c.y) < bottom {
            band.triangle(clip, [a, b, c], texture);
        }
    }
}

#[inline]
fn mix(hash: u64, value: u64) -> u64 {
    (hash ^ value).wrapping_mul(0xff51_afd7_ed55_8ccd).rotate_left(29)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Mesh, Pos2, Rect, pos2};
    use egui::epaint::ImageDelta;

    fn raster() -> Raster {
        let mut raster = Raster::default();
        let image = egui::ColorImage::filled([4, 4], Color32::WHITE);
        let mut delta = TexturesDelta::default();
        delta.push(TextureId::default(), ImageDelta::full(image, Default::default()));
        raster.update(&delta);
        delta.clear();
        raster
    }

    fn run(raster: &mut Raster, meshes: Vec<Mesh>) -> (Vec<u32>, usize) {
        let all = Rect::from_min_max(Pos2::ZERO, pos2(100.0, 200.0));
        let items: Vec<_> =
            meshes.into_iter().map(|mesh| ClippedPrimitive { clip_rect: all, primitive: Primitive::Mesh(mesh) }).collect();
        let (mut out, mut bands) = (vec![0; 100 * 200], 0);
        raster.paint(&items, 1.0, (100, 200), Color32::BLACK, |top, rows, pixels| {
            assert_eq!(pixels.len(), rows * 100);
            out[top * 100..(top + rows) * 100].copy_from_slice(pixels);
            bands += 1;
        });
        (out, bands)
    }

    #[test]
    fn fan_has_no_gap_and_no_overlap() {
        // Un disque translucide en éventail : chaque pixel couvert l'est une seule fois.
        let mut mesh = Mesh::default();
        let color = Color32::from_rgba_premultiplied(128, 128, 128, 128);
        mesh.colored_vertex(pos2(50.3, 90.7), color);
        for i in 0..37 {
            let angle = i as f32 / 37.0 * std::f32::consts::TAU;
            mesh.colored_vertex(pos2(50.3 + 40.0 * angle.cos(), 90.7 + 40.0 * angle.sin()), color);
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 37);
        }
        let (out, _) = run(&mut raster(), vec![mesh]);
        assert!(out.iter().all(|&p| p == 0 || p == 0x0080_8080));
        let covered = out.iter().filter(|&&p| p != 0).count() as f32;
        assert!((covered - 5000.0).abs() < 80.0, "{covered}");
    }

    #[test]
    fn only_changed_bands_are_redrawn() {
        let mut raster = raster();
        let square = |y: f32| {
            let mut mesh = Mesh::default();
            mesh.add_colored_rect(Rect::from_min_max(pos2(10.0, y), pos2(20.0, y + 10.0)), Color32::RED);
            mesh
        };
        let (out, bands) = run(&mut raster, vec![square(5.0)]);
        assert_eq!((bands, out[5 * 100 + 10], out[5 * 100 + 20], out[4 * 100 + 10]), (4, 0x00ff_0000, 0, 0));
        assert_eq!(run(&mut raster, vec![square(5.0)]).1, 0);
        assert_eq!(run(&mut raster, vec![square(6.0)]).1, 1);
        assert_eq!(run(&mut raster, vec![square(150.0)]).1, 2);
        raster.invalidate();
        assert_eq!(run(&mut raster, vec![square(150.0)]).1, 4);
    }

    #[test]
    fn blending() {
        let mut dst = 0x0020_4060;
        blend(&mut dst, pack(Color32::from_rgba_premultiplied(127, 127, 127, 127)));
assert_eq!(dst, 0x008f_9faf);
    }
}
