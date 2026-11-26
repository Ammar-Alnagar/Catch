use anyhow::{bail, Result};
use std::path::Path;
use which::which;

/// User-facing preference for the CMake generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeneratorPreference {
    #[default]
    Auto,
    Ninja,
    Make,
}

impl GeneratorPreference {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "ninja" => Ok(Self::Ninja),
            "make" | "makefiles" | "unix-makefiles" | "unix makefiles" => Ok(Self::Make),
            _ => bail!(
                "Unsupported generator '{}'. Expected one of: auto, ninja, make.",
                value.trim()
            ),
        }
    }
}

impl std::fmt::Display for GeneratorPreference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Auto => write!(f, "auto"),
            Self::Ninja => write!(f, "ninja"),
            Self::Make => write!(f, "make"),
        }
    }
}

/// Read the generator that was used to configure an existing build directory.
pub fn read_cached_generator(build_dir: &Path) -> Option<String> {
    let cache_path = build_dir.join("CMakeCache.txt");
    let content = std::fs::read_to_string(cache_path).ok()?;

    content.lines().find_map(|line| {
        line.strip_prefix("CMAKE_GENERATOR:")
            .and_then(|rest| rest.split_once('='))
            .map(|(_, value)| value.trim())
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    })
}

/// Detect a Make program that CMake can drive on this platform.
pub fn detect_make_generator() -> Option<&'static str> {
    if cfg!(windows) {
        if which("mingw32-make").is_ok() {
            Some("MinGW Makefiles")
        } else if which("nmake").is_ok() {
            Some("NMake Makefiles")
        } else {
            None
        }
    } else if which("make").is_ok() || which("gmake").is_ok() {
        Some("Unix Makefiles")
    } else {
        None
    }
}

fn ensure_cached_tool_available(
    cached: &str,
    ninja_available: bool,
    make_generator: Option<&str>,
) -> Result<()> {
    let cached_lower = cached.to_ascii_lowercase();
    if cached_lower.contains("ninja") && !ninja_available {
        bail!(
            "The build directory was configured with CMake generator '{}', but 'ninja' was not found in PATH.",
            cached
        );
    }
    if cached_lower.contains("makefiles") && make_generator.is_none() {
        bail!(
            "The build directory was configured with CMake generator '{}', but no Make program was found in PATH.",
            cached
        );
    }
    Ok(())
}

/// Decide which `-G` value (if any) to pass to CMake.
///
/// Returning `None` means the build directory already has a compatible
/// generator, so CMake should keep using its cached choice.
pub fn resolve_generator(
    preference: GeneratorPreference,
    cached: Option<&str>,
    ninja_available: bool,
    make_generator: Option<&str>,
) -> Result<Option<String>> {
    match preference {
        GeneratorPreference::Auto => {
            if let Some(cached) = cached {
                ensure_cached_tool_available(cached, ninja_available, make_generator)?;
                return Ok(None);
            }
            if ninja_available {
                Ok(Some("Ninja".to_string()))
            } else {
                Ok(make_generator.map(str::to_string))
            }
        }
        GeneratorPreference::Ninja => {
            if let Some(cached) = cached {
                if cached.to_ascii_lowercase().contains("ninja") {
                    ensure_cached_tool_available(cached, ninja_available, make_generator)?;
                    return Ok(None);
                }
                bail!(
                    "The build directory is already configured with CMake generator '{}'. \
                     Delete the build directory or use '--generator auto' / '--generator make'.",
                    cached
                );
            }
            if !ninja_available {
                bail!("Ninja was requested, but 'ninja' was not found in PATH.");
            }
            Ok(Some("Ninja".to_string()))
        }
        GeneratorPreference::Make => {
            if let Some(cached) = cached {
                if cached.to_ascii_lowercase().contains("makefiles") {
                    ensure_cached_tool_available(cached, ninja_available, make_generator)?;
                    return Ok(None);
                }
                bail!(
                    "The build directory is already configured with CMake generator '{}'. \
                     Delete the build directory or use '--generator auto' / '--generator ninja'.",
                    cached
                );
            }
            match make_generator {
                Some(generator) => Ok(Some(generator.to_string())),
                None => {
                    bail!("Make was requested, but no supported Make program was found in PATH.")
                }
            }
        }
    }
}
