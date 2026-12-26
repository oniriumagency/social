//! Cómo está el nodo, para que se sepa cuál de sus dos mitades falla (ADR-031).
//!
//! El nodo encendido lo deja escrito en su carpeta y `social-node status` lo lee. No lleva
//! direcciones ni llaves (I-4).

use std::path::Path;

use social_core::Json;

/// Sin novedades en este tiempo, el nodo está apagado.
const OLD: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Health {
    /// La lista responde: el administrador puede leer su base de datos.
    pub list: bool,
    /// El portero está vivo.
    pub door: bool,
    /// Escucha, o no se le pidió.
    pub listening: bool,
    /// Nodos conectados.
    pub nodes: usize,
    /// Tiene la lista al día.
    pub synced: bool,
}

impl Health {
    pub fn to_bytes(self, now: i64) -> Vec<u8> {
        let nodes = i64::try_from(self.nodes).unwrap_or(i64::MAX);
        Json::Object(
            [
                ("at", Json::Int(now)),
                ("list", Json::Bool(self.list)),
                ("door", Json::Bool(self.door)),
                ("listening", Json::Bool(self.listening)),
                ("nodes", Json::Int(nodes)),
                ("synced", Json::Bool(self.synced)),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
        )
        .to_canonical_vec()
    }

    /// `None` si el nodo está apagado.
    pub fn read(file: &Path, now: i64) -> Option<Self> {
        let json = Json::parse(&std::fs::read(file).ok()?).ok()?;
        let fields = json.as_object()?;
        let flag = |name: &str| fields.get(name).and_then(Json::as_bool);
        let at = fields.get("at").and_then(Json::as_int)?;
        if now.abs_diff(at) > OLD.unsigned_abs() {
            return None;
        }
        Some(Self {
            list: flag("list")?,
            door: flag("door")?,
            listening: flag("listening")?,
            nodes: usize::try_from(fields.get("nodes")?.as_int()?).ok()?,
            synced: flag("synced")?,
        })
    }

    /// Las dos mitades funcionan. Estar solo o poniéndose al día no es un fallo.
    pub const fn works(self) -> bool {
        self.list && self.door && self.listening
    }

    pub fn describe(self) -> String {
        let list = if self.list {
            "funciona"
        } else {
            "FALLA: no responde su base de datos"
        };
        let door = match (self.door, self.listening) {
            (false, _) => "FALLA: se cerró o no arranca. Se vuelve a abrir solo",
            (true, false) => "FALLA: no puede escuchar en la dirección configurada",
            (true, true) => "funciona",
        };
        let synced = if self.synced { "sí" } else { "todavía no" };
        format!(
            "Administrador (la lista): {list}\nPortero (la red):         {door}\n\
             Nodos conectados:         {}\nLista al día:             {synced}",
            self.nodes
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn it_says_which_half_fails() {
        let good = Health {
            list: true,
            door: true,
            listening: true,
            nodes: 2,
            synced: false,
        };
        assert!(good.works() && !good.describe().contains("FALLA"));
        let text = Health {
            door: false,
            ..good
        }
        .describe();
        assert!(text.lines().next().unwrap().contains("funciona"));
        assert!(text.lines().nth(1).unwrap().contains("FALLA"));
        let text = Health {
            list: false,
            ..good
        }
        .describe();
        assert!(text.lines().next().unwrap().contains("FALLA"));
        assert!(text.lines().nth(1).unwrap().contains("funciona"));
    }
}
