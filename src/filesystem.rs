use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt, OpenOptionsSyncExt};
use cap_std::fs::{Dir, OpenOptions};
use std::{
    future::Future,
    io,
    path::{Component, Path, PathBuf},
    pin::Pin,
    sync::Arc,
};
use tokio::io::{AsyncRead, AsyncSeek, ReadBuf};
use tower_http::services::fs::{Backend, File};

pub mod url;

#[derive(Clone)]
pub struct SafeRoot(pub Arc<Dir>);

pub enum Node {
    Directory(Dir),
    File(std::fs::File),
}

pub fn unavailable() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

pub fn is_unavailable(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied | io::ErrorKind::NotADirectory
    ) || matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENXIO))
}

impl SafeRoot {
    pub fn open(path: &Path) -> io::Result<Self> {
        let dir = Dir::open_ambient_dir(path, cap_std::ambient_authority())?;
        // Verify enumeration permission now, rather than deferring startup failure.
        dir.entries()?;
        Ok(Self(Arc::new(dir)))
    }

    pub fn resolve(&self, components: &[String]) -> io::Result<Node> {
        let mut dir = self.0.try_clone()?;
        let Some((leaf, parents)) = components.split_last() else {
            return Ok(Node::Directory(dir));
        };
        for name in parents {
            url::validate_name(name).map_err(|_| unavailable())?;
            dir = dir.open_dir_nofollow(name)?;
        }
        Self::child(&dir, leaf)
    }

    pub fn child(dir: &Dir, name: &str) -> io::Result<Node> {
        url::validate_name(name).map_err(|_| unavailable())?;
        let kind = dir.symlink_metadata(name)?.file_type();
        if kind.is_dir() {
            return Ok(Node::Directory(dir.open_dir_nofollow(name)?));
        }
        if !kind.is_file() {
            return Err(unavailable());
        }
        let mut options = OpenOptions::new();
        options.read(true).follow(FollowSymlinks::No).nonblock(true);
        let file = dir.open_with(name, &options)?.into_std();
        if !file.metadata()?.is_file() {
            return Err(unavailable());
        }
        Ok(Node::File(file))
    }

    fn backend_components(path: &Path) -> io::Result<Vec<String>> {
        path.components()
            .filter_map(|part| match part {
                Component::CurDir => None,
                Component::Normal(name) => {
                    Some(name.to_str().ok_or_else(unavailable).and_then(|name| {
                        url::validate_name(name).map_err(|_| unavailable())?;
                        Ok(name.to_owned())
                    }))
                }
                _ => Some(Err(unavailable())),
            })
            .collect()
    }
}

pub struct OpenFile {
    stream: tokio::fs::File,
    metadata: std::fs::Metadata,
}

impl AsyncRead for OpenFile {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncSeek for OpenFile {
    fn start_seek(mut self: Pin<&mut Self>, position: io::SeekFrom) -> io::Result<()> {
        Pin::new(&mut self.stream).start_seek(position)
    }
    fn poll_complete(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<u64>> {
        Pin::new(&mut self.stream).poll_complete(cx)
    }
}

impl File for OpenFile {
    type Metadata = std::fs::Metadata;
    type MetadataFuture<'a> = std::future::Ready<io::Result<Self::Metadata>>;
    fn metadata(&self) -> Self::MetadataFuture<'_> {
        std::future::ready(Ok(self.metadata.clone()))
    }
}

impl Backend for SafeRoot {
    type File = OpenFile;
    type Metadata = std::fs::Metadata;
    type OpenFuture = Pin<Box<dyn Future<Output = io::Result<OpenFile>> + Send>>;
    type MetadataFuture = Pin<Box<dyn Future<Output = io::Result<Self::Metadata>> + Send>>;

    fn open(&self, path: PathBuf) -> Self::OpenFuture {
        let root = self.clone();
        Box::pin(async move {
            let file = tokio::task::spawn_blocking(move || {
                match root.resolve(&Self::backend_components(&path)?)? {
                    Node::File(file) => Ok(file),
                    Node::Directory(_) => Err(unavailable()),
                }
            })
            .await??;
            let metadata = file.metadata()?;
            Ok(OpenFile {
                stream: tokio::fs::File::from_std(file),
                metadata,
            })
        })
    }

    fn metadata(&self, path: PathBuf) -> Self::MetadataFuture {
        let root = self.clone();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                match root.resolve(&Self::backend_components(&path)?)? {
                    Node::File(file) => file.metadata(),
                    Node::Directory(dir) => dir.into_std_file().metadata(),
                }
            })
            .await?
        })
    }
}
