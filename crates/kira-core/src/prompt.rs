//! What the user sends to an agent: text and, optionally, images.

use crate::{Error, Result, base64};

/// Most images in one message.
pub const MAX_IMAGES: usize = 20;
/// Largest image accepted.
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

/// A user message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prompt {
    /// Identifies the message in [`AgentEvent::PromptsRead`](crate::AgentEvent::PromptsRead);
    /// `None` if nobody needs to know when the agent reads it.
    pub id: Option<i64>,
    /// The text.
    pub text: String,
    /// Attached images, at most [`MAX_IMAGES`].
    images: Vec<Image>,
}

impl Prompt {
    /// A message with images.
    ///
    /// # Errors
    ///
    /// [`Error::TooManyImages`] beyond [`MAX_IMAGES`].
    pub fn with_images(text: impl Into<String>, images: Vec<Image>) -> Result<Self> {
        if images.len() > MAX_IMAGES {
            return Err(Error::TooManyImages);
        }
        Ok(Self {
            id: None,
            text: text.into(),
            images,
        })
    }

    /// Attached images, in order.
    pub fn images(&self) -> &[Image] {
        &self.images
    }
}

impl From<String> for Prompt {
    fn from(text: String) -> Self {
        Self {
            id: None,
            text,
            images: Vec::new(),
        }
    }
}

impl From<&str> for Prompt {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

/// Image formats agents understand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageType {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// WebP.
    Webp,
}

impl ImageType {
    /// MIME type, such as `image/png`.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }

    /// Told by the first bytes, which a file name or clipboard can get wrong.
    fn detect(data: &[u8]) -> Option<Self> {
        if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if data.starts_with(b"\xff\xd8\xff") {
            Some(Self::Jpeg)
        } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
            Some(Self::Webp)
        } else {
            None
        }
    }
}

/// An image held in memory, so the agent needs no access to any file.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    kind: ImageType,
    data: Vec<u8>,
}

impl Image {
    /// Accepts the contents of an image file.
    ///
    /// # Errors
    ///
    /// [`Error::ImageTooLarge`] or [`Error::UnsupportedImage`].
    pub fn new(data: Vec<u8>) -> Result<Self> {
        if data.len() > MAX_IMAGE_BYTES {
            return Err(Error::ImageTooLarge);
        }
        let kind = ImageType::detect(&data).ok_or(Error::UnsupportedImage)?;
        Ok(Self { kind, data })
    }

    /// Its format.
    pub fn kind(&self) -> ImageType {
        self.kind
    }

    /// Its contents in standard base64, as agents take them.
    pub fn to_base64(&self) -> String {
        base64::encode(&self.data)
    }

    /// Its contents.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Without the contents, which would flood any log.
impl std::fmt::Debug for Image {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Image({:?}, {} bytes)",
            self.kind,
            self.data.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_images_by_their_contents() {
        let png = Image::new(b"\x89PNG\r\n\x1a\nrest".to_vec()).expect("png");
        assert_eq!(png.kind(), ImageType::Png);
        let webp = Image::new(b"RIFF\0\0\0\0WEBPrest".to_vec()).expect("webp");
        assert_eq!(webp.kind(), ImageType::Webp);
        assert!(matches!(
            Image::new(b"<svg/>".to_vec()),
            Err(Error::UnsupportedImage)
        ));
    }

    #[test]
    fn bounds_size_and_number_of_images() {
        let huge = vec![0; MAX_IMAGE_BYTES + 1];
        assert!(matches!(Image::new(huge), Err(Error::ImageTooLarge)));

        let image = Image::new(b"GIF89a".to_vec()).expect("gif");
        let many = vec![image; MAX_IMAGES + 1];
        assert!(matches!(
            Prompt::with_images("", many),
            Err(Error::TooManyImages)
        ));
    }
}
