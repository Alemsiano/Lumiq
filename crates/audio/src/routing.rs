//! Selección de dispositivos sin depender del orden de enumeración de Windows.
use crate::{Endpoint, Flow};

/// Política elegida para una ruta de Lumiq.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    /// Seguir el dispositivo multimedia predeterminado.
    Default,
    /// Conservar un dispositivo concreto. Esperar si no está presente.
    Fixed(String),
    /// Al conectarse un único dispositivo activo, pasar a él. Si hay varios,
    /// resolver con el predeterminado, nunca según un índice arbitrario.
    Latest,
}

/// Estado independiente por dirección. No concede acceso al micrófono.
pub struct Route {
    flow: Flow,
    policy: Selection,
    previous: Option<Vec<String>>,
    current: Option<String>,
    default: Option<String>,
}

impl Route {
    /// Inicializa una ruta sin abrir el dispositivo.
    pub fn new(flow: Flow, policy: Selection) -> Self {
        Self {
            flow,
            policy,
            previous: None,
            current: None,
            default: None,
        }
    }

    /// Devuelve el identificador local seleccionado o None si la ruta está en pausa.
    pub fn selected(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// Reconcilia la lista de endpoints activos. Devuelve true solo al cambiar la ruta.
    pub fn refresh(&mut self, endpoints: &[Endpoint]) -> bool {
        let endpoints = || endpoints.iter().filter(|d| d.flow == self.flow);
        let default = endpoints().find(|d| d.default).map(|d| d.id.clone());
        let active: Vec<_> = endpoints().map(|d| d.id.clone()).collect();
        let next = match &self.policy {
            Selection::Default => default.clone(),
            Selection::Fixed(id) => active.contains(id).then(|| id.clone()),
            Selection::Latest => {
                let arrivals: Vec<_> = active
                    .iter()
                    .filter(|id| self.previous.as_ref().is_some_and(|old| !old.contains(id)))
                    .collect();
                if let [new] = arrivals.as_slice() {
                    Some((*new).clone())
                } else if default != self.default && default.is_some() {
                    default.clone()
                } else {
                    self.current
                        .clone()
                        .filter(|id| active.contains(id))
                        .or_else(|| default.clone())
                }
            }
        };
        self.default = default;
        self.previous = Some(active);
        let changed = self.current != next;
        self.current = next;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn endpoint(id: &str, default: bool) -> Endpoint {
        Endpoint {
            flow: Flow::Input,
            id: id.into(),
            name: "Etiqueta duplicada".into(),
            microphone: true,
            default,
        }
    }
    #[test]
    fn latest_only_switches_once_on_arrival_and_falls_back_on_unplug() {
        let mut route = Route::new(Flow::Input, Selection::Latest);
        let old = endpoint("a", true);
        let new = endpoint("b", false);
        assert!(route.refresh(std::slice::from_ref(&old)));
        assert!(route.refresh(&[old.clone(), new.clone()]));
        assert_eq!(route.selected(), Some("b"));
        assert!(!route.refresh(&[new.clone(), old.clone()]));
        assert!(route.refresh(&[old]));
        assert_eq!(route.selected(), Some("a"));
        assert!(route.refresh(&[]));
        assert_eq!(route.selected(), None);
        assert!(route.refresh(&[new]));
    }
    #[test]
    fn pinned_input_never_substitutes_a_different_microphone() {
        let mut route = Route::new(Flow::Input, Selection::Fixed("a".into()));
        assert!(route.refresh(&[endpoint("a", false)]));
        assert!(route.refresh(&[endpoint("b", true)]));
        assert_eq!(route.selected(), None);
        assert!(!route.refresh(&[Endpoint {
            flow: Flow::Output,
            ..endpoint("a", true)
        }]));
        assert!(route.refresh(&[endpoint("a", false)]));
    }
    #[test]
    fn default_policy_requires_a_confirmed_default() {
        let mut route = Route::new(Flow::Input, Selection::Default);
        assert!(!route.refresh(&[endpoint("a", false)]));
        assert!(route.refresh(&[endpoint("a", true)]));
        assert!(route.refresh(&[endpoint("a", false), endpoint("b", true)]));
        assert_eq!(route.selected(), Some("b"));
    }
    #[test]
    fn simultaneous_arrivals_do_not_pick_an_arbitrary_input() {
        let mut route = Route::new(Flow::Input, Selection::Latest);
        assert!(!route.refresh(&[]));
        assert!(!route.refresh(&[endpoint("a", false), endpoint("b", false)]));
        assert_eq!(route.selected(), None);
    }
}
