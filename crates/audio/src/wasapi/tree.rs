//! Resuelve relaciones de padre e hijo solo al añadir un segundo proceso.
use super::*;
use std::collections::HashMap;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

/// Una reserva existe mientras se activa o se conserva un cliente de captura.
pub(super) struct Root<'a> {
    owner: &'a Audio,
    pid: u32,
}

impl Drop for Root<'_> {
    fn drop(&mut self) {
        self.owner.roots.borrow_mut().retain(|&p| p != self.pid);
    }
}

impl Audio {
    pub(super) fn reserve(&self, pid: u32) -> Result<Root<'_>> {
        let mut roots = self.roots.borrow_mut();
        if !roots.is_empty() {
            let parents = snapshot()?;
            for &other in roots.iter() {
                if !disjoint(&parents, other, pid) {
                    return Err(Error::new(
                        E_INVALIDARG,
                        "Árbol duplicado, solapado o no verificable",
                    ));
                }
            }
        }
        roots.push(pid);
        Ok(Root { owner: self, pid })
    }
}

fn snapshot() -> Result<HashMap<u32, u32>> {
    let mut parents = HashMap::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: snapshot de procesos sin módulos, hilos ni memoria. Windows escribe
    // en la estructura con dwSize inicializado. Solo se conservan pares de PID.
    unsafe {
        let list = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        Process32FirstW(list.0, &mut entry)?;
        loop {
            parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            match Process32NextW(list.0, &mut entry) {
                Ok(()) => continue,
                Err(e) if e.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0) => break,
                Err(e) => return Err(e),
            }
        }
    }
    Ok(parents)
}

fn disjoint(parents: &HashMap<u32, u32>, a: u32, b: u32) -> bool {
    if a == 0
        || b == 0
        || a == b
        || !parents.contains_key(&a)
        || !parents.contains_key(&b)
        || parents[&a] == b
        || parents[&b] == a
    {
        return false;
    }
    // Un PID antiguo puede reaparecer por encima del ancestro común. Al llegar
    // al padre de la otra raíz ya hemos descartado la descendencia directa en
    // esta rama. La otra dirección se verifica por separado.
    fn excludes(parents: &HashMap<u32, u32>, mut pid: u32, excluded: u32) -> bool {
        let common = parents[&excluded];
        for _ in 0..=parents.len() {
            if pid == excluded {
                return false;
            }
            if pid == 0 || pid == common {
                return true;
            }
            // Es normal que un padre antiguo ya no exista. Ninguna de las
            // dos raíces autorizadas puede faltar en esta instantánea.
            let Some(&next) = parents.get(&pid) else {
                return true;
            };
            pid = next;
        }
        false
    }
    excludes(parents, a, b) && excludes(parents, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parent_child_grandchild_and_duplicates_are_rejected_in_both_orders() {
        let p = HashMap::from([(1, 0), (2, 1), (3, 2), (4, 1)]);
        for (a, b) in [(1, 2), (1, 3), (2, 2), (0, 1), (9, 1)] {
            assert!(!disjoint(&p, a, b));
            assert!(!disjoint(&p, b, a));
        }
        assert!(disjoint(&p, 2, 4));
        assert!(disjoint(&p, 4, 3));
    }
    #[test]
    fn cyclic_snapshot_is_rejected() {
        assert!(!disjoint(&HashMap::from([(3, 2), (2, 3), (4, 1)]), 3, 4));
    }
    #[test]
    fn siblings_do_not_depend_on_stale_ancestors() {
        let p = HashMap::from([(1, 2), (2, 1), (3, 2), (4, 2), (5, 3)]);
        assert!(disjoint(&p, 3, 4));
        assert!(!disjoint(&p, 3, 5));
        assert!(!disjoint(&p, 5, 3));
    }
}
