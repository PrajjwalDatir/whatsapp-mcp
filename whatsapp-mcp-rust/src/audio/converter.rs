use crate::error::{Result, WhatsAppMcpError};
use std::path::Path;
use tempfile::NamedTempFile;

pub struct AudioConverter;

impl AudioConverter {
    pub fn new() -> Result<Self> {
        Ok(AudioConverter)
    }

    fn is_ffmpeg_available() -> bool {
        std::process::Command::new("ffmpeg")
            .arg("-version")
            .output()
            .is_ok()
    }

    // Exactly matching Python convert_to_opus_ogg function using shell ffmpeg
    pub fn convert_to_opus_ogg(
        &self,
        input_file: &str,
        output_file: Option<&str>,
        bitrate: &str,
        sample_rate: u32,
    ) -> Result<String> {
        if !Path::new(input_file).exists() {
            return Err(WhatsAppMcpError::FileNotFound(format!(
                "Input file not found: {}",
                input_file
            )));
        }

        if !Self::is_ffmpeg_available() {
            return Err(WhatsAppMcpError::AudioConversion(
                "FFmpeg is not available. Please install ffmpeg to use audio conversion."
                    .to_string(),
            ));
        }

        // If no output file is specified, replace the extension with .ogg - exactly matching Python logic
        let output_path = if let Some(output) = output_file {
            output.to_string()
        } else {
            let input_path = Path::new(input_file);
            let stem = input_path.file_stem().unwrap_or_default();
            let parent = input_path.parent().unwrap_or_else(|| Path::new("."));
            parent
                .join(format!("{}.ogg", stem.to_string_lossy()))
                .to_string_lossy()
                .to_string()
        };

        // Ensure the output directory exists - exactly matching Python logic
        if let Some(output_dir) = Path::new(&output_path).parent() {
            if !output_dir.exists() {
                std::fs::create_dir_all(output_dir)?;
            }
        }

        // Build the ffmpeg command - exactly matching Python parameters
        let mut cmd = std::process::Command::new("ffmpeg");
        cmd.args(&[
            "-i",
            input_file,
            "-c:a",
            "libopus",
            "-b:a",
            bitrate,
            "-ar",
            &sample_rate.to_string(),
            "-application",
            "voip", // Optimize for voice
            "-vbr",
            "on", // Variable bitrate
            "-compression_level",
            "10", // Maximum compression
            "-frame_duration",
            "60", // 60ms frames (good for voice)
            "-y", // Overwrite output file if it exists
            &output_path,
        ]);

        // Run the ffmpeg command and capture output - exactly matching Python error handling
        let output = cmd.output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(WhatsAppMcpError::AudioConversion(format!(
                "Failed to convert audio. You likely need to install ffmpeg: {}",
                stderr
            )));
        }

        Ok(output_path)
    }

    // Exactly matching Python convert_to_opus_ogg_temp function
    pub fn convert_to_opus_ogg_temp(
        &self,
        input_file: &str,
        bitrate: &str,
        sample_rate: u32,
    ) -> Result<String> {
        // Create a temporary file with .ogg extension - exactly matching Python logic
        let temp_file = NamedTempFile::with_suffix(".ogg")?;
        let _temp_path = temp_file.path().to_string_lossy().to_string();

        // Prevent the temp file from being deleted automatically
        let temp_path_persist = temp_file
            .into_temp_path()
            .keep()
            .map_err(|e| WhatsAppMcpError::Io(e.error))?;
        let final_temp_path = temp_path_persist.to_string_lossy().to_string();

        match self.convert_to_opus_ogg(input_file, Some(&final_temp_path), bitrate, sample_rate) {
            Ok(path) => Ok(path),
            Err(e) => {
                // Clean up the temporary file if conversion fails - exactly matching Python logic
                let _ = std::fs::remove_file(&final_temp_path);
                Err(e)
            }
        }
    }

    // Main conversion function with Python defaults
    pub fn convert_to_opus_ogg_default(&self, input_file: &str) -> Result<String> {
        self.convert_to_opus_ogg_temp(input_file, "32k", 24000)
    }
}
