//! RustRaytracer: Samples/Raytracer (raytracer.c) in Rust.
//!
//! All the math is f32 in Rust (software floating point on a 68000);
//! only drawing goes to the Toolbox. sqrt and floor are here because
//! `core` has none, and calling C's would pass floats between LLVM and
//! GCC code, which is not tested yet.
#![no_std]

use core::ptr::null_mut;
use macos_rt as _; // heap and panic handler
use macos_sys::*;

fn sqrtf(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    // A first guess from the exponent bits, then Newton steps.
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    for _ in 0..3 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn floorf(x: f32) -> f32 {
    let t = x as i32 as f32;
    if t > x { t - 1.0 } else { t }
}

/// 31-bit pseudo-random numbers, like C's rand() in Retro68's libc.
struct Rand(u32);
impl Rand {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1103515245).wrapping_add(12345);
        self.0 >> 1
    }
}

const XC: f32 = 0.0;
const YC: f32 = 0.0;
const ZC: f32 = -6.0;
const R: f32 = 1.0;

struct Scene {
    lxn: f32,
    lyn: f32,
    lzn: f32,
}

/// Distance along the ray to the sphere, if it is hit in front.
fn hit_sphere(x0: f32, y0: f32, z0: f32, dx: f32, dy: f32, dz: f32) -> Option<f32> {
    let (x0c, y0c, z0c) = (x0 - XC, y0 - YC, z0 - ZC);
    let a = dx * dx + dy * dy + dz * dz;
    let b = 2.0 * (x0c * dx + y0c * dy + z0c * dz);
    let c = x0c * x0c + y0c * y0c + z0c * z0c - R * R;
    let d = b * b - 4.0 * a * c;
    if d >= 0.0 {
        Some((-b - sqrtf(d)) / (2.0 * a))
    } else {
        None
    }
}

impl Scene {
    /// Brightness (0..1) seen along a ray; n more reflections.
    fn ray(&self, n: i32, x0: f32, y0: f32, z0: f32, dx: f32, dy: f32, dz: f32) -> f32 {
        if let Some(t) = hit_sphere(x0, y0, z0, dx, dy, dz) {
            if t > 0.0 {
                let (x, y, z) = (x0 + dx * t, y0 + dy * t, z0 + dz * t);
                let (dx2, dy2, dz2) = (x - XC, y - YC, z - ZC);
                let l = 2.0 * (dx2 * dx + dy2 * dy + dz2 * dz);
                let reflected = if n != 0 {
                    self.ray(n - 1, x, y, z, dx - l * dx2, dy - l * dy2, dz - l * dz2)
                } else {
                    0.0
                };
                let lambert = (dx2 * self.lxn + dy2 * self.lyn + dz2 * self.lzn).max(0.0);
                return 0.2 + 0.4 * lambert + 0.4 * reflected;
            }
        }
        if dy < 0.0 {
            let t = (-1.5 - y0) / dy;
            let x = x0 + dx * t;
            let z = z0 + dz * t;
            let mut color = if (floorf(x) as i32 + floorf(z) as i32) % 2 != 0 { 0.8 } else { 0.1 };
            if matches!(hit_sphere(x, -1.5, z, self.lxn, self.lyn, self.lzn), Some(ts) if ts >= 0.0) {
                color *= 0.2;
            }
            let v = color + 0.5 * self.ray(n - 1, x, -1.5, z, dx, -dy, dz);
            return v.min(1.0);
        }
        (dy * 0.3).max(0.0)
    }
}

#[no_mangle]
pub extern "C" fn rust_main() -> i32 {
    unsafe {
        InitGraf(&raw mut qd.thePort);
        InitFonts();
        InitWindows();
        InitMenus();

        let mut r = qd.screenBits.bounds;
        SetRect(&mut r, r.left + 5, r.top + 45, r.right - 5, r.bottom - 5);
        let win = NewWindow(null_mut(), &r, pstr!(b"Raytracer (Rust Version)").as_ptr(),
                            1, 0, -1isize as WindowPtr, 0, 0);
        SetPort(win);
        r = (*win).portRect;
        EraseRect(&r);

        let (lx, ly, lz) = (-2.0f32, 4.0f32, 3.0f32);
        let lenl = 1.0 / sqrtf(lx * lx + ly * ly + lz * lz);
        let scene = Scene { lxn: lx * lenl, lyn: ly * lenl, lzn: lz * lenl };

        let cx = r.right / 2;
        let cy = r.bottom / 2;
        let w = r.right as usize;
        let accum_v = core::slice::from_raw_parts_mut(NewPtrClear((4 * w) as Size) as *mut f32, w);
        let mut rng = Rand(1);
        let mut accum = 0.0f32;

        let start = TickCount();
        for y in 0..r.bottom {
            for x in 0..r.right {
                let dx = (x - cx) as f32;
                let dy = -(y - cy) as f32;
                let dz = -cx as f32;
                let n1 = 1.0 / sqrtf(dx * dx + dy * dy + dz * dz);
                let pixel = scene.ray(1, 0.0, 0.0, 0.0, n1 * dx, n1 * dy, n1 * dz);

                // Error diffusion to the right and down, with a little noise.
                let thresh = rng.next() as f32 / (32767.0 * 65536.0);
                let thresh = 0.5 + 0.4 * (thresh - 0.5);
                accum += pixel + accum_v[x as usize];
                if accum >= thresh {
                    accum -= 1.0;
                } else {
                    MoveTo(x, y);
                    Line(0, 0);
                }
                accum /= 2.0;
                accum_v[x as usize] = accum;
            }
            if Button() != 0 {
                return 0;
            }
        }
        let end = TickCount();

        let mut num = [0u8; 256];
        let pps = r.right as f32 * r.bottom as f32 / (end - start).max(1) as f32 * 60.0;
        NumToString(pps as i32, num.as_mut_ptr());
        let label = pstr!(b"pps = ").as_ptr();
        SetRect(&mut r, 10, 10, 10 + StringWidth(label) + StringWidth(num.as_ptr()) + 10, 30);
        PaintRect(&r);
        PenMode(patXor as i16);
        FrameRect(&r);
        MoveTo(15, 25);
        TextMode(srcBic as i16);
        DrawString(label);
        DrawString(num.as_ptr());

        while Button() == 0 {}
        FlushEvents(everyEvent as i16, -1);
    }
    0
}
