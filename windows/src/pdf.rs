//! PDF pages rendered to PNG: on Windows with the renderer built into Windows
//! (Windows.Data.Pdf), on Linux with PDFium. Rotation and crop box are applied
//! by the renderer.
use crate::Result;
use std::path::Path;

#[cfg(windows)]
mod imp {
    use crate::{fail, Result};
    use std::path::Path;
    use windows::core::HSTRING;
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};

    pub struct PdfDoc {
        doc: PdfDocument,
    }
    fn unreadable<T>(_: T) -> crate::Error {
        crate::Error::Fail("The PDF cannot be read, is locked or has no pages.".into())
    }
    impl PdfDoc {
        pub fn open(path: &Path) -> Result<PdfDoc> {
            unsafe {
                let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
            }
            let absolute = std::path::absolute(path).or_else(|e| fail(e.to_string()))?;
            let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(absolute.as_os_str())).map_err(unreadable)?.get().map_err(unreadable)?;
            let doc = PdfDocument::LoadFromFileAsync(&file).map_err(unreadable)?.get().map_err(unreadable)?;
            Ok(PdfDoc { doc })
        }
        pub fn page_count(&self) -> usize {
            self.doc.PageCount().unwrap_or(0) as usize
        }
        /// Windows.Data.Pdf does not list annotations.
        pub fn has_annotations(&self, _: usize) -> bool {
            false
        }
        /// Page size in points, after rotation.
        pub fn page_size(&self, index: usize) -> Result<(f64, f64)> {
            let page = self.doc.GetPage(index as u32).or_else(|_| fail(format!("Cannot read PDF page {}.", index + 1)))?;
            let size = page.Size().or_else(|_| fail(format!("Cannot read PDF page {}.", index + 1)))?;
            // Windows reports DIPs (1/96 inch).
            Ok((size.Width as f64 * 72.0 / 96.0, size.Height as f64 * 72.0 / 96.0))
        }
        pub fn render_png(&self, index: usize, long_side: u32) -> Result<Vec<u8>> {
            let err = |_| crate::Error::Fail(format!("Cannot render the image of page {}.", index + 1));
            let (w, h) = self.page_size(index)?;
            let scale = long_side as f64 / w.max(h);
            let page = self.doc.GetPage(index as u32).map_err(err)?;
            let options = PdfPageRenderOptions::new().map_err(err)?;
            options.SetDestinationWidth(((w * scale).round() as u32).max(1)).map_err(err)?;
            options.SetDestinationHeight(((h * scale).round() as u32).max(1)).map_err(err)?;
            let stream = InMemoryRandomAccessStream::new().map_err(err)?;
            page.RenderWithOptionsToStreamAsync(&stream, &options).map_err(err)?.get().map_err(err)?;
            let size = stream.Size().map_err(err)? as u32;
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).map_err(err)?).map_err(err)?;
            reader.LoadAsync(size).map_err(err)?.get().map_err(err)?;
            let mut data = vec![0u8; size as usize];
            reader.ReadBytes(&mut data).map_err(err)?;
            if !data.starts_with(b"\x89PNG") {
                return fail(format!("Cannot render the image of page {}.", index + 1));
            }
            Ok(data)
        }
    }
}

/// Linux (and developer builds on macOS): PDFium, the renderer in Chrome. The
/// copy shipped next to the app is used only if it is exactly the file the app
/// was built with; otherwise the system's libpdfium. Rotation and crop box are
/// applied by PDFium.
#[cfg(not(windows))]
mod imp {
    use crate::{fail, Result};
    use pdfium_render::prelude::*;
    use std::path::{Path, PathBuf};

    const BUNDLED_PDFIUM_SHA256: Option<&str> = option_env!("PPTSHOWTOOLS_BUNDLED_PDFIUM_SHA256");

    fn library() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("PPTSHOWTOOLS_PDFIUM").map(PathBuf::from) {
            return p.is_file().then_some(p);
        }
        let dir = crate::updater::app_path().parent()?.to_path_buf();
        let bundled = Pdfium::pdfium_platform_library_name_at_path(&dir);
        let expected = BUNDLED_PDFIUM_SHA256?;
        (bundled.is_file() && crate::package::checksum_file(&bundled).is_ok_and(|h| h.eq_ignore_ascii_case(expected))).then_some(bundled)
    }

    fn pdfium() -> Result<&'static Pdfium> {
        static PDFIUM: std::sync::OnceLock<std::result::Result<Pdfium, String>> = std::sync::OnceLock::new();
        let loaded = PDFIUM.get_or_init(|| {
            let bindings = match library() {
                Some(path) => Pdfium::bind_to_library(path),
                None => Pdfium::bind_to_system_library(),
            };
            bindings.map(Pdfium::new).map_err(|_| "The PDF renderer (PDFium) is missing. Reinstall PPT Show Tools.".to_string())
        });
        match loaded {
            Ok(p) => Ok(p),
            Err(e) => fail(e.clone()),
        }
    }

    pub struct PdfDoc {
        doc: PdfDocument<'static>,
    }
    impl PdfDoc {
        pub fn open(path: &Path) -> Result<PdfDoc> {
            let doc = pdfium()?.load_pdf_from_file(path, None).or_else(|_| fail("The PDF cannot be read, is locked or has no pages."))?;
            Ok(PdfDoc { doc })
        }
        pub fn page_count(&self) -> usize {
            self.doc.pages().len() as usize
        }
        fn page(&self, index: usize) -> Result<PdfPage<'static>> {
            self.doc.pages().get(index as PdfPageIndex).or_else(|_| fail(format!("Cannot read PDF page {}.", index + 1)))
        }
        pub fn has_annotations(&self, index: usize) -> bool {
            self.page(index).is_ok_and(|p| !p.annotations().is_empty())
        }
        /// Page size in points, after rotation.
        pub fn page_size(&self, index: usize) -> Result<(f64, f64)> {
            let page = self.page(index)?;
            Ok((page.width().value as f64, page.height().value as f64))
        }
        pub fn render_png(&self, index: usize, long_side: u32) -> Result<Vec<u8>> {
            let err = || format!("Cannot render the image of page {}.", index + 1);
            let (w, h) = self.page_size(index)?;
            let scale = long_side as f64 / w.max(h);
            let (pw, ph) = (((w * scale).round() as i32).max(1), ((h * scale).round() as i32).max(1));
            let page = self.page(index)?;
            let config = PdfRenderConfig::new().set_target_size(pw, ph).set_clear_color(PdfColor::WHITE).render_form_data(false).render_annotations(false);
            let image = page.render_with_config(&config).and_then(|b| b.as_image()).or_else(|_| fail(err()))?;
            let mut data = std::io::Cursor::new(vec![]);
            image.to_rgb8().write_to(&mut data, image::ImageFormat::Png).or_else(|_| fail(err()))?;
            Ok(data.into_inner())
        }
    }
}

pub struct PdfDoc(imp::PdfDoc);
impl PdfDoc {
    pub fn open(path: &Path) -> Result<PdfDoc> {
        imp::PdfDoc::open(path).map(PdfDoc)
    }
    pub fn page_count(&self) -> usize {
        self.0.page_count()
    }
    pub fn page_size(&self, i: usize) -> Result<(f64, f64)> {
        self.0.page_size(i)
    }
    pub fn has_annotations(&self, i: usize) -> bool {
        self.0.has_annotations(i)
    }
    pub fn render_png(&self, i: usize, long_side: u32) -> Result<Vec<u8>> {
        self.0.render_png(i, long_side)
    }
}
