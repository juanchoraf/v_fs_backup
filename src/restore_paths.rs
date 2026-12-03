fn resolve_backup_output_path(to: &Path) -> Result<PathBuf> {
    let text = to.to_string_lossy();
    let looks_like_directory = text.ends_with('/') || text.ends_with('\\') || to.is_dir();
    if looks_like_directory {
        fs::create_dir_all(to)
            .with_context(|| format!("failed to create archive directory {}", to.display()))?;
        Ok(to.join(format!("v_fs_backup-{}.fsb", now_unix_seconds())))
    } else {
        Ok(ensure_fsb_extension(to))
    }
}

fn ensure_fsb_extension(path: &Path) -> PathBuf {
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(ARCHIVE_EXTENSION))
    {
        return path.to_path_buf();
    }

    let mut path = path.as_os_str().to_os_string();
    path.push(".fsb");
    PathBuf::from(path)
}

fn safe_restore_path(root: &Path, archive_path: &str) -> Result<Option<PathBuf>> {
    let normalized = archive_path.replace('\\', "/");
    if normalized.is_empty() || normalized.starts_with('/') || normalized.contains('\0') {
        bail!("unsafe archive path: {archive_path:?}");
    }

    let mut parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }

    if parts.is_empty() {
        return Ok(None);
    }

    let mut target = root.to_path_buf();
    for part in parts {
        let mut components = Path::new(part).components();
        if !matches!(components.next(), Some(std::path::Component::Normal(_)))
            || components.next().is_some()
        {
            bail!("unsafe archive path: {archive_path:?}");
        }
        target.push(part);
    }
    Ok(Some(target))
}

fn create_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create parent directory {}", parent.display()))?;
    }
    Ok(())
}

fn prepare_restore_target(path: &Path, overwrite: bool) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !overwrite {
                bail!("restore target already exists: {}", path.display());
            }
            let file_type = metadata.file_type();
            if file_type.is_dir() && !file_type.is_symlink() {
                bail!(
                    "restore target is an existing directory and will not be replaced: {}",
                    path.display()
                );
            }
            fs::remove_file(path)
                .with_context(|| format!("failed to remove existing {}", path.display()))?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("failed to inspect {}", path.display()));
        }
    }
    Ok(())
}
