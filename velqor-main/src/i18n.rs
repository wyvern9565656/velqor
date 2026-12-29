//! Idiomas da interface (português, inglês e espanhol).
//!
//! Como funciona:
//! - O código-fonte continua escrito em português. Todo texto de interface passa por
//!   `tr("texto em português")`, que devolve a tradução do idioma atual (ou o próprio
//!   texto, se o idioma for português ou a frase não estiver na tabela).
//! - Textos com `format!` viram `crate::tr_fmt!("pt", "en", "es", args...)`: as três
//!   versões ficam lado a lado e o compilador confere os marcadores de cada uma.
//! - A tabela de `tr` está em `i18n_table.rs`: uma linha por frase (pt, en, es).
//!
//! Para adicionar um idioma: crie a variante em `Lang`, uma coluna em `i18n_table.rs`
//! (e em `lookup`), e um braço extra em `tr_fmt!`. Para uma frase nova: escreva-a em
//! português no código com `tr("...")` e acrescente a linha na tabela.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Pt,
    En,
    Es,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Pt, Lang::En, Lang::Es];

    /// Código curto salvo nos ajustes.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Pt => "pt",
            Lang::En => "en",
            Lang::Es => "es",
        }
    }

    /// Nome do idioma escrito nele mesmo.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Pt => "Português",
            Lang::En => "English",
            Lang::Es => "Español",
        }
    }

    /// Aceita "pt", "pt_BR", "pt-BR.UTF-8", "en_US", "es"…; o resto cai em inglês.
    pub fn from_code(code: &str) -> Lang {
        let code = code.trim().to_lowercase();
        if code.starts_with("pt") {
            Lang::Pt
        } else if code.starts_with("es") {
            Lang::Es
        } else {
            Lang::En
        }
    }

    /// Idioma do sistema (variáveis de ambiente de locale); inglês se não houver.
    pub fn detect() -> Lang {
        for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
            if let Ok(value) = std::env::var(var) {
                if !value.trim().is_empty() && value != "C" && value != "POSIX" {
                    return Lang::from_code(&value);
                }
            }
        }
        Lang::En
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::En,
        2 => Lang::Es,
        _ => Lang::Pt,
    }
}

pub fn set_lang(lang: Lang) {
    let v = match lang {
        Lang::Pt => 0,
        Lang::En => 1,
        Lang::Es => 2,
    };
    CURRENT.store(v, Ordering::Relaxed);
}

fn lookup<'a>(s: &'a str, lang: Lang) -> &'a str {
    static MAP: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        crate::i18n_table::TABLE
            .iter()
            .map(|(pt, en, es)| (*pt, (*en, *es)))
            .collect()
    });
    match map.get(s) {
        Some((en, es)) => match lang {
            Lang::En => *en,
            Lang::Es => *es,
            Lang::Pt => s,
        },
        None => s,
    }
}

/// Traduz um texto escrito em português para o idioma atual.
pub fn tr(s: &str) -> &str {
    match lang() {
        Lang::Pt => s,
        other => lookup(s, other),
    }
}

/// `format!` em três idiomas: `tr_fmt!("{} faixas", "{} tracks", "{} pistas", n)`.
#[macro_export]
macro_rules! tr_fmt {
    ($pt:literal, $en:literal, $es:literal $($rest:tt)*) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::Pt => format!($pt $($rest)*),
            $crate::i18n::Lang::En => format!($en $($rest)*),
            $crate::i18n::Lang::Es => format!($es $($rest)*),
        }
    };
}
