//! La ubicación del usuario.

use h3o::{CellIndex, LatLng, Resolution};

use crate::ZoneError;

/// Dónde está el dispositivo (`docs/07` R1).
///
/// No guarda la latitud ni la longitud: al crearse se queda solo con la celda de resolución 9
/// que las contiene, de unos 350 m de ancho, y nadie de fuera de esta biblioteca puede leerla.
/// A propósito no implementa `Serialize`, `Debug`, `Display`, `Clone` ni ningún otro rasgo con
/// el que pueda acabar en un registro, un mensaje de error o la red (I-2).
///
/// ```compile_fail,E0277
/// let here = social_zones::Coordinates::new(0.0, 0.0).unwrap();
/// println!("{here:?}");
/// ```
///
/// ```compile_fail,E0277
/// let here = social_zones::Coordinates::new(0.0, 0.0).unwrap();
/// serde_json::to_string(&here);
/// ```
pub struct Coordinates {
    pub(crate) cell: CellIndex,
}

impl Coordinates {
    /// De grados decimales.
    ///
    /// # Errors
    /// [`ZoneError::Coordinates`] si no es un punto de la Tierra. El error no lo repite.
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, ZoneError> {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return Err(ZoneError::Coordinates);
        }
        let point = LatLng::new(latitude, longitude).map_err(|_| ZoneError::Coordinates)?;
        Ok(Self {
            cell: point.to_cell(Resolution::Nine),
        })
    }
}
