//! Decoding soundboard files into interleaved stereo `f32`.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// A decoded clip, already folded down to stereo.
pub struct Decoded {
    pub samples: Arc<[f32]>,
    pub rate: u32,
    pub channels: usize,
    pub duration_s: f32,
}

/// Decode any format symphonia supports (wav, flac, ogg, mp3, m4a/aac).
pub fn decode(path: &Path) -> Result<Decoded, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(extension);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("unsupported format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| "file has no audio track".to_string())?;
    let track_id = track.id;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("unsupported codec: {e}"))?;

    let mut rate = track.codec_params.sample_rate.unwrap_or(48_000);

    let mut stereo: Vec<f32> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(err) => return Err(format!("read error: {err}")),
        };

        if packet.track_id() != track_id {
            continue;
        }

        let audio_buf = match decoder.decode(&packet) {
            Ok(buf) => buf,
            // A corrupt packet should not kill the whole import.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(format!("decode error: {err}")),
        };

        let spec = *audio_buf.spec();
        rate = spec.rate;
        let channels = spec.channels.count().max(1);

        let mut sample_buf = SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec);
        sample_buf.copy_interleaved_ref(audio_buf);
        let samples = sample_buf.samples();

        stereo.reserve(samples.len() / channels * 2);
        for frame in samples.chunks_exact(channels) {
            let left = frame[0];
            let right = if channels > 1 { frame[1] } else { frame[0] };
            stereo.push(left);
            stereo.push(right);
        }
    }

    if stereo.is_empty() {
        return Err("decoded zero samples".into());
    }

    let frames = stereo.len() / 2;
    let duration_s = frames as f32 / rate as f32;

    Ok(Decoded {
        samples: stereo.into(),
        rate,
        channels: 2,
        duration_s,
    })
}

/// Human friendly name for a file: stem with separators turned into spaces.
pub fn display_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.replace(['_', '-'], " "))
        .unwrap_or_else(|| "Untitled".into())
}
