use anyhow::Result;
use image::{RgbImage, Rgb};
use imageproc::drawing::{draw_line_segment_mut, draw_text_mut, draw_filled_rect_mut};
use imageproc::rect::Rect;
use rusttype::{Font, Scale};
use std::process::Command;
use std::path::PathBuf;
use crate::config::{Config, ColorStop};
use crate::spectrogram::OverlayAnalysis;

/// Layout constants
const LEGEND_WIDTH: u32 = 60;       // Width of color bar on right
const LEGEND_PADDING: u32 = 10;      // Padding around legend
const LABEL_MARGIN: i32 = 50;        // Margin to avoid label overlap
const OVERLAY_ALPHA: f32 = 0.65;
const OVERLAY_THICKNESS_CENTROID: u32 = 2;
const OVERLAY_THICKNESS_PEAK: u32 = 2;
const OVERLAY_THICKNESS_RMS: u32 = 2;
const OVERLAY_RMS_BAND_TOP: f32 = 0.72; // Draw RMS in lower 28% to reduce clutter

/// Rendering options for the final image
pub struct RenderOptions {
    pub linear: bool,
    pub show_rolloff: bool,
    pub rolloff_frequencies: Option<Vec<f32>>, // Hz per time frame
    pub overlay_analysis: Option<OverlayAnalysis>, // Per-frame analysis vectors
    pub show_overlay_centroid: bool,
    pub show_overlay_rms: bool,
    pub show_overlay_peak: bool,
}

/// Prepare the final image with overlays and optional color bar
pub fn prepare_final_image(
    spectrogram: RgbImage, 
    sample_rate: u32, 
    duration_secs: f64, 
    config: &Config, 
    options: RenderOptions,
) -> Result<RgbImage> {
    let font = load_font(config)?;
    let font = match font {
        Some(f) => f,
        None => return Ok(spectrogram),
    };

    let spec_width = spectrogram.width();
    let spec_height = spectrogram.height();
    
    // Create wider image to accommodate color bar on the right
    let total_width = spec_width + LEGEND_WIDTH + LEGEND_PADDING;
    let mut img = RgbImage::from_pixel(total_width, spec_height, Rgb([0, 0, 0]));
    
    // Copy spectrogram to left portion
    for y in 0..spec_height {
        for x in 0..spec_width {
            img.put_pixel(x, y, *spectrogram.get_pixel(x, y));
        }
    }

    let font_size = 20.0;
    let small_font_size = 14.0;
    let scale = Scale { x: font_size, y: font_size };
    let small_scale = Scale { x: small_font_size, y: small_font_size };
    let text_color = Rgb([255, 255, 255]);
    let outline_color = Rgb([0, 0, 0]);
    let line_color = Rgb([200, 200, 200]); 
    let rolloff_color = Rgb([255, 200, 50]); // Yellow/orange for rolloff line
    let centroid_color = Rgb([70, 220, 255]);
    let peak_color = Rgb([255, 80, 210]);
    let rms_color = Rgb([100, 255, 120]);
    
    // Helper to draw outlined text
    let draw_outlined_text = |img: &mut RgbImage, text: &str, x: i32, y: i32, s: Scale| {
        for ox in -1..=1 {
            for oy in -1..=1 {
                if ox != 0 || oy != 0 {
                    draw_text_mut(img, outline_color, x + ox, y + oy, s, &font, text);
                }
            }
        }
        draw_text_mut(img, text_color, x, y, s, &font, text);
    };

    let nyquist = sample_rate as f32 / 2.0;

    // Draw frequency axis labels
    draw_frequency_axis(
        &mut img, 
        sample_rate, 
        options.linear, 
        spec_height, 
        line_color, 
        &|img, text, x, y| draw_outlined_text(img, text, x, y, scale)
    );

    // Draw time axis labels
    draw_time_axis(
        &mut img, 
        duration_secs, 
        spec_width, 
        spec_height, 
        line_color, 
        &|img, text, x, y| draw_outlined_text(img, text, x, y, scale)
    );

    // Draw axis title labels (small, subtle)
    // "Hz" near top-left corner
    draw_outlined_text(&mut img, "Hz", 5, 5, small_scale);
    
    // "Time" near bottom-right of spectrogram area
    let time_label_x = (spec_width as i32) - 40;
    let time_label_y = (spec_height as i32) - 18;
    draw_outlined_text(&mut img, "Time", time_label_x, time_label_y, small_scale);

    // Draw scale type indicator (top-right corner of spectrogram)
    let scale_label = if options.linear { "LINEAR" } else { "LOG" };
    let scale_x = (spec_width as i32) - 55;
    draw_outlined_text(&mut img, scale_label, scale_x, 5, small_scale);

    // Draw spectral rolloff line if enabled
    if options.show_rolloff {
        if let Some(ref rolloff_freqs) = options.rolloff_frequencies {
            draw_rolloff_line(
                &mut img, 
                rolloff_freqs, 
                spec_width, 
                spec_height, 
                nyquist, 
                options.linear, 
                rolloff_color
            );
        }
    }

    if options.show_overlay_centroid || options.show_overlay_rms || options.show_overlay_peak {
        if let Some(ref overlays) = options.overlay_analysis {
            draw_analysis_overlays(
                &mut img,
                overlays,
                spec_width,
                spec_height,
                nyquist,
                options.linear,
                options.show_overlay_centroid,
                options.show_overlay_rms,
                options.show_overlay_peak,
                centroid_color,
                rms_color,
                peak_color,
            );
            draw_overlay_legend(
                &mut img,
                spec_width,
                options.show_overlay_centroid,
                options.show_overlay_rms,
                options.show_overlay_peak,
                centroid_color,
                rms_color,
                peak_color,
                &|img, text, x, y| draw_outlined_text(img, text, x, y, small_scale),
            );
        }
    }

    // Draw color bar / legend on the right side
    draw_color_bar(
        &mut img,
        &config.colors.stops,
        spec_width,
        spec_height,
        &|img, text, x, y| draw_outlined_text(img, text, x, y, small_scale)
    );

    Ok(img)
}

fn draw_frequency_axis<F>(
    img: &mut RgbImage,
    sample_rate: u32,
    linear: bool,
    height: u32,
    line_color: Rgb<u8>,
    draw_text: &F,
) where F: Fn(&mut RgbImage, &str, i32, i32) {
    let nyquist = sample_rate as f32 / 2.0;
    let height_i = height as i32;

    if linear {
        let step_khz = 5.0;
        let mut freq = 0.0;
        
        while freq <= nyquist / 1000.0 {
            let y_ratio = freq * 1000.0 / nyquist;
            let y_pos = (height as f32 * (1.0 - y_ratio)) as i32;
            
            // Skip if too close to bottom edge (overlap zone)
            if y_pos >= 0 && y_pos < height_i && y_pos < height_i - LABEL_MARGIN {
                draw_line_segment_mut(img, (0.0, y_pos as f32), (10.0, y_pos as f32), line_color);
                let label = format!("{}k", freq as i32);
                draw_text(img, &label, 15, y_pos - 10);
            }
            freq += step_khz;
        }
    } else {
        let freqs = [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0];
        let min_freq = 20.0;
        let max_freq = nyquist;

        for &freq in freqs.iter() {
            if freq > max_freq { break; }
            
            let y_ratio = (freq / min_freq).log10() / (max_freq / min_freq).log10();
            let y_pos = (height as f32 - 1.0 - (y_ratio * height as f32)) as i32;

            // Skip if too close to bottom edge (overlap zone)
            if y_pos >= 0 && y_pos < height_i && y_pos < height_i - LABEL_MARGIN {
                draw_line_segment_mut(img, (0.0, y_pos as f32), (10.0, y_pos as f32), line_color);
                
                let label = if freq >= 1000.0 {
                    format!("{}k", freq / 1000.0)
                } else {
                    format!("{}", freq as i32)
                };
                
                draw_text(img, &label, 15, y_pos - 10);
            }
        }
    }
}

fn draw_time_axis<F>(
    img: &mut RgbImage,
    duration_secs: f64,
    width: u32,
    height: u32,
    line_color: Rgb<u8>,
    draw_text: &F,
) where F: Fn(&mut RgbImage, &str, i32, i32) {
    let step_secs = if duration_secs < 60.0 { 10.0 } else { 30.0 };
    let width_i = width as i32;
    let height_f = height as f32;
    let mut t = 0.0;
    
    while t <= duration_secs {
        let x_ratio = t / duration_secs;
        let x_pos = (width as f32 * x_ratio as f32) as i32;
        
        if x_pos >= 0 && x_pos < width_i {
            draw_line_segment_mut(
                img, 
                (x_pos as f32, height_f), 
                (x_pos as f32, height_f - 10.0), 
                line_color
            );
            
            let minutes = (t / 60.0).floor() as i32;
            let seconds = (t % 60.0) as i32;
            let label = format!("{}:{:02}", minutes, seconds);
            
            // Offset first label to the right, others centered around tick
            let text_x = if t == 0.0 { x_pos + 5 } else { x_pos - 15 };
            draw_text(img, &label, text_x, height as i32 - 28);
        }
        t += step_secs;
    }
}

fn draw_rolloff_line(
    img: &mut RgbImage,
    rolloff_freqs: &[f32],
    width: u32,
    height: u32,
    nyquist: f32,
    linear: bool,
    color: Rgb<u8>,
) {
    let min_freq = 20.0f32;
    let height_f = height as f32;
    
    let mut prev_point: Option<(f32, f32)> = None;
    
    for (i, &freq) in rolloff_freqs.iter().enumerate() {
        let x = (i as f32 / rolloff_freqs.len() as f32) * width as f32;
        
        // Convert frequency to Y position
        let y = if linear {
            let y_ratio = freq / nyquist;
            height_f * (1.0 - y_ratio)
        } else {
            if freq < min_freq {
                height_f - 1.0
            } else {
                let y_ratio = (freq / min_freq).log10() / (nyquist / min_freq).log10();
                height_f - 1.0 - (y_ratio * height_f)
            }
        };
        
        let y = y.max(0.0).min(height_f - 1.0);
        
        if let Some((px, py)) = prev_point {
            draw_line_segment_mut(img, (px, py), (x, y), color);
        }
        
        prev_point = Some((x, y));
    }
}

fn draw_analysis_overlays(
    img: &mut RgbImage,
    overlays: &OverlayAnalysis,
    width: u32,
    height: u32,
    nyquist: f32,
    linear: bool,
    show_centroid: bool,
    show_rms: bool,
    show_peak: bool,
    centroid_color: Rgb<u8>,
    rms_color: Rgb<u8>,
    peak_color: Rgb<u8>,
) {
    if show_centroid {
        let centroid = resample_to_width(&overlays.spectral_centroid_hz, width);
        draw_frequency_series(
            img,
            &centroid,
            width,
            height,
            nyquist,
            linear,
            centroid_color,
            OVERLAY_THICKNESS_CENTROID,
            OVERLAY_ALPHA,
        );
    }

    if show_peak {
        let peak = resample_to_width(&overlays.peak_frequency_hz, width);
        draw_frequency_series(
            img,
            &peak,
            width,
            height,
            nyquist,
            linear,
            peak_color,
            OVERLAY_THICKNESS_PEAK,
            OVERLAY_ALPHA,
        );
    }

    if show_rms {
        let rms = resample_to_width(&overlays.spectral_rms, width);
        draw_normalized_series(
            img,
            &rms,
            width,
            height,
            rms_color,
            OVERLAY_THICKNESS_RMS,
            OVERLAY_ALPHA,
        );
    }
}

fn draw_overlay_legend<F>(
    img: &mut RgbImage,
    spec_width: u32,
    show_centroid: bool,
    show_rms: bool,
    show_peak: bool,
    centroid_color: Rgb<u8>,
    rms_color: Rgb<u8>,
    peak_color: Rgb<u8>,
    draw_text: &F,
) where F: Fn(&mut RgbImage, &str, i32, i32) {
    let panel_w = 170i32;
    let panel_x = (spec_width as i32 - panel_w - 8).max(8);
    let mut y = 22i32;

    let entries = [
        (show_centroid, "Centroid", centroid_color),
        (show_peak, "Peak", peak_color),
        (show_rms, "RMS", rms_color),
    ];

    for (enabled, label, color) in entries {
        if !enabled {
            continue;
        }
        draw_filled_rect_mut(img, Rect::at(panel_x, y + 2).of_size(14, 6), color);
        draw_text(img, label, panel_x + 20, y - 2);
        y += 16;
    }
}

fn resample_to_width(values: &[f32], width: u32) -> Vec<f32> {
    if width == 0 || values.is_empty() {
        return Vec::new();
    }

    let num_values = values.len();
    let width_max = width.saturating_sub(1) as f32;
    let value_max = num_values.saturating_sub(1) as f32;

    (0..width as usize)
        .map(|x| {
            let pos = if width <= 1 || num_values <= 1 {
                0.0
            } else {
                (x as f32 / width_max) * value_max
            };
            let idx = (pos as usize).min(num_values - 1);
            values[idx]
        })
        .collect()
}

fn draw_frequency_series(
    img: &mut RgbImage,
    values_hz: &[f32],
    width: u32,
    height: u32,
    nyquist: f32,
    linear: bool,
    color: Rgb<u8>,
    thickness: u32,
    alpha: f32,
) {
    let min_freq = 20.0f32;
    let height_f = height as f32;
    let width_max = width.saturating_sub(1) as f32;
    let x_denom = (values_hz.len().saturating_sub(1)).max(1) as f32;
    let mut prev_point: Option<(f32, f32)> = None;

    for (i, &freq_raw) in values_hz.iter().enumerate() {
        let freq = freq_raw.max(0.0).min(nyquist);
        let x = if width <= 1 || values_hz.len() <= 1 {
            0.0
        } else {
            (i as f32 / x_denom) * width_max
        };

        let y = if linear {
            let y_ratio = freq / nyquist.max(1e-6);
            height_f - 1.0 - (y_ratio * (height_f - 1.0))
        } else if freq < min_freq {
            height_f - 1.0
        } else {
            let y_ratio = (freq / min_freq).log10() / (nyquist / min_freq).log10();
            height_f - 1.0 - (y_ratio * (height_f - 1.0))
        };

        let y = y.max(0.0).min(height_f - 1.0);
        if let Some((px, py)) = prev_point {
            draw_blended_line(img, px, py, x, y, color, thickness, alpha);
        }
        prev_point = Some((x, y));
    }
}

fn draw_normalized_series(
    img: &mut RgbImage,
    values: &[f32],
    width: u32,
    height: u32,
    color: Rgb<u8>,
    thickness: u32,
    alpha: f32,
) {
    if values.is_empty() || width == 0 || height == 0 {
        return;
    }

    let min_v = values
        .iter()
        .fold(f32::INFINITY, |acc, &v| if v < acc { v } else { acc });
    let max_v = values
        .iter()
        .fold(f32::NEG_INFINITY, |acc, &v| if v > acc { v } else { acc });
    let range = (max_v - min_v).max(1e-9);
    let height_f = height as f32;
    let width_max = width.saturating_sub(1) as f32;
    let x_denom = (values.len().saturating_sub(1)).max(1) as f32;

    let mut prev_point: Option<(f32, f32)> = None;
    for (i, &v) in values.iter().enumerate() {
        let norm = ((v - min_v) / range).max(0.0).min(1.0);
        let x = if width <= 1 || values.len() <= 1 {
            0.0
        } else {
            (i as f32 / x_denom) * width_max
        };
        let y_min = height_f * OVERLAY_RMS_BAND_TOP;
        let y = (height_f - 1.0) - (norm * ((height_f - 1.0) - y_min));
        if let Some((px, py)) = prev_point {
            draw_blended_line(img, px, py, x, y, color, thickness, alpha);
        }
        prev_point = Some((x, y));
    }
}

fn draw_blended_line(
    img: &mut RgbImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgb<u8>,
    thickness: u32,
    alpha: f32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    let radius = (thickness.saturating_sub(1) / 2) as i32;

    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = x0 + dx * t;
        let y = y0 + dy * t;
        let cx = x.round() as i32;
        let cy = y.round() as i32;

        for oy in -radius..=radius {
            for ox in -radius..=radius {
                blend_pixel(img, cx + ox, cy + oy, color, alpha);
            }
        }
    }
}

fn blend_pixel(img: &mut RgbImage, x: i32, y: i32, color: Rgb<u8>, alpha: f32) {
    if x < 0 || y < 0 {
        return;
    }
    let (x, y) = (x as u32, y as u32);
    if x >= img.width() || y >= img.height() {
        return;
    }

    let a = alpha.clamp(0.0, 1.0);
    let mut p = *img.get_pixel(x, y);
    p.0[0] = ((p.0[0] as f32 * (1.0 - a)) + (color.0[0] as f32 * a)) as u8;
    p.0[1] = ((p.0[1] as f32 * (1.0 - a)) + (color.0[1] as f32 * a)) as u8;
    p.0[2] = ((p.0[2] as f32 * (1.0 - a)) + (color.0[2] as f32 * a)) as u8;
    img.put_pixel(x, y, p);
}

fn draw_color_bar<F>(
    img: &mut RgbImage,
    stops: &[ColorStop],
    spec_width: u32,
    height: u32,
    draw_text: &F,
) where F: Fn(&mut RgbImage, &str, i32, i32) {
    let bar_x = spec_width + LEGEND_PADDING;
    let bar_width = 15;
    let bar_margin = 20;
    let bar_height = height - 2 * bar_margin;
    
    // Create gradient for the bar
    let gradient = create_gradient_map(stops, bar_height as usize);
    
    // Draw the color bar (reversed: top = high dB, bottom = low dB)
    for y in 0..bar_height {
        let color = gradient[(bar_height - 1 - y) as usize];
        draw_filled_rect_mut(
            img, 
            Rect::at(bar_x as i32, (bar_margin + y) as i32).of_size(bar_width, 1), 
            color
        );
    }
    
    // Draw border around bar
    let border_color = Rgb([150, 150, 150]);
    draw_line_segment_mut(img, (bar_x as f32, bar_margin as f32), ((bar_x + bar_width) as f32, bar_margin as f32), border_color);
    draw_line_segment_mut(img, (bar_x as f32, (bar_margin + bar_height) as f32), ((bar_x + bar_width) as f32, (bar_margin + bar_height) as f32), border_color);
    draw_line_segment_mut(img, (bar_x as f32, bar_margin as f32), (bar_x as f32, (bar_margin + bar_height) as f32), border_color);
    draw_line_segment_mut(img, ((bar_x + bar_width) as f32, bar_margin as f32), ((bar_x + bar_width) as f32, (bar_margin + bar_height) as f32), border_color);
    
    // Draw dB labels
    let label_x = (bar_x + bar_width + 3) as i32;
    draw_text(img, "0dB", label_x, bar_margin as i32);
    draw_text(img, "-50", label_x, (bar_margin + bar_height / 2) as i32 - 5);
    draw_text(img, "-100", label_x, (bar_margin + bar_height) as i32 - 12);
}

fn create_gradient_map(stops: &[ColorStop], size: usize) -> Vec<Rgb<u8>> {
    if size == 0 {
        return Vec::new();
    }
    if stops.is_empty() {
        return vec![Rgb([0, 0, 0]); size];
    }

    let mut map = Vec::with_capacity(size);
    let mut sorted_stops = stops.to_vec();
    sorted_stops.sort_by(|a, b| a.position.partial_cmp(&b.position).unwrap());
    let pos_denom = (size.saturating_sub(1)).max(1) as f32;
    
    for i in 0..size {
        let pos = i as f32 / pos_denom;
        let mut start_stop = &sorted_stops[0];
        let mut end_stop = &sorted_stops[sorted_stops.len() - 1];
        
        for w in sorted_stops.windows(2) {
            if pos >= w[0].position && pos <= w[1].position {
                start_stop = &w[0];
                end_stop = &w[1];
                break;
            }
        }
        
        let range = end_stop.position - start_stop.position;
        let t = if range.abs() < f32::EPSILON { 0.0 } else { (pos - start_stop.position) / range };
        
        let start_color = hex_to_rgb(&start_stop.color);
        let end_color = hex_to_rgb(&end_stop.color);
        
        let r = (start_color[0] as f32 * (1.0 - t) + end_color[0] as f32 * t) as u8;
        let g = (start_color[1] as f32 * (1.0 - t) + end_color[1] as f32 * t) as u8;
        let b = (start_color[2] as f32 * (1.0 - t) + end_color[2] as f32 * t) as u8;
        
        map.push(Rgb([r, g, b]));
    }
    map
}

#[inline(always)]
fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        [r, g, b]
    } else {
        [0, 0, 0]
    }
}

fn load_font(config: &Config) -> Result<Option<Font<'static>>> {
    let font_path = config.font_path.clone()
        .or_else(get_system_font_path)
        .or_else(|| {
            [
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                "/System/Library/Fonts/Helvetica.ttc",
                "C:\\Windows\\Fonts\\arial.ttf"
            ].iter()
             .map(PathBuf::from)
             .find(|p| p.exists())
        });

    match font_path {
        Some(path) if path.exists() => {
            let font_data = std::fs::read(&path)?;
            Ok(Font::try_from_vec(font_data))
        }
        _ => Ok(None),
    }
}

fn get_system_font_path() -> Option<PathBuf> {
    let output = Command::new("fc-match")
        .arg("--format=%{file}")
        .output()
        .ok()?;
        
    if output.status.success() {
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !path_str.is_empty() {
            let path = PathBuf::from(path_str);
            if path.exists() {
                return Some(path);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrogram::OverlayAnalysis;

    #[test]
    fn resample_to_width_includes_last_value_at_right_edge() {
        let values = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let out = resample_to_width(&values, 3);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], 10.0);
        assert_eq!(out[2], 50.0);
    }

    #[test]
    fn resample_to_width_handles_small_and_empty_inputs() {
        assert!(resample_to_width(&[], 10).is_empty());
        assert!(resample_to_width(&[1.0, 2.0], 0).is_empty());
        assert_eq!(resample_to_width(&[7.0], 4), vec![7.0, 7.0, 7.0, 7.0]);
    }

    #[test]
    fn draw_analysis_overlays_changes_pixels_when_enabled() {
        let mut img = RgbImage::from_pixel(16, 8, Rgb([0, 0, 0]));
        let overlays = OverlayAnalysis {
            spectral_centroid_hz: vec![1000.0, 2000.0, 3000.0, 4000.0],
            spectral_rms: vec![0.1, 0.4, 0.2, 0.8],
            peak_frequency_hz: vec![500.0, 3000.0, 6000.0, 1000.0],
        };

        draw_analysis_overlays(
            &mut img,
            &overlays,
            16,
            8,
            24_000.0,
            true,
            true,
            true,
            true,
            Rgb([70, 220, 255]),
            Rgb([100, 255, 120]),
            Rgb([255, 80, 210]),
        );

        let changed = img.pixels().any(|p| p.0 != [0, 0, 0]);
        assert!(changed, "overlay rendering should draw non-black pixels");
    }
}
