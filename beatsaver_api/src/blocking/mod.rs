use ureq::Body;
use ureq::http::Response;
use schema_gen::HTTPRequest;
use crate::{get, BeatSaverAPI, WriteError};

#[derive(thiserror::Error, Debug)]
pub enum RequestError {
    #[error(transparent)]
    UReq(#[from] ureq::Error),
    #[error(transparent)]
    ErrRes(#[from] ErrorResponse),
}

#[derive(thiserror::Error, Debug)]
pub enum DownloadError {
    #[error(transparent)]
    Request(RequestError),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<WriteError> for DownloadError {
    fn from(value: WriteError) -> Self {
        match value {
            WriteError::IoError(io) => Self::Io(io),
            WriteError::ZipError(zip) => Self::Zip(zip),
        }
    }
}

impl<T: Into<RequestError>> From<T> for DownloadError {
    fn from(value: T) -> Self {
        Self::Request(value.into())
    }
}

#[derive(thiserror::Error, Debug)]
#[error("Error-state response")]
pub struct ErrorResponse(pub Response<Body>);

impl BeatSaverAPI {
    /// Returns a full query url such as `https://api.beatsaver.com/search/v1/0?q=somewhere%20out%20there`
    fn format_request(&self, req: &impl HTTPRequest) -> String {
        format!("{}?{}", self.endpoint.format_request(req), req.query_string())
    }

    fn make_request<T: HTTPRequest>(&self, req: &T, size_limit: Option<u64>) -> Result<T::Response, RequestError> {
        let r = self.format_request(req);
        let mut res = Self::request_raw(r)?;

        if let Some(size) = size_limit {
            Ok(res
                .body_mut()
                .with_config()
                .limit(size)
                .read_json()?
            )
        } else {
            Ok(res.body_mut().read_json()?)
        }
    }

    /// fetches the url query verbatim and returns the response after checking for success.
    fn request_raw(url_query: String) -> Result<Response<Body>, RequestError> {
        let res = ureq::get(url_query).call()?;

        if res.status().is_success() {
            Ok(res)
        } else {
            Err(ErrorResponse(res).into())
        }
    }

}

pub trait BlockingAPI {
    fn download_from_id(&self, id: impl ToString) -> Result<Vec<u8>, DownloadError>;
}

impl BlockingAPI for BeatSaverAPI {
    /// Downloads and returns the zip file bytes.
    /// for convenience, you can then pass this to
    /// `BeatSaberAPI::write_zip` or `BeatSaberAPI::extract_zip`
    fn download_from_id(&self, id: impl ToString) -> Result<Vec<u8>, DownloadError> {
        let req = get::MapsId { id: id.to_string() };
        let map_detail = self.make_request(&req, None)?;

        let mut versions = map_detail.versions.unwrap();
        versions.sort_by_key(|v| v.created_at.unwrap());
        let latest = versions.pop().unwrap();
        let url = latest.download_url.unwrap();

        let mut resp = Self::request_raw(url)?;

        let zip_data = resp
            .body_mut()
            .with_config()
            .limit(15 * 1024 * 1024) // beatsaver limit is 15MB
            .read_to_vec()?;


        Ok(zip_data)
    }

}