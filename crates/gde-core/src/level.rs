//! Indicador de nível da área: o personagem está acima ou abaixo do nível do lugar?
//!
//! Porte de `level.service.ts`. Só usa o que o log diz — nível do personagem (`is now level`) e
//! nível da área (`Generating level N`) — e a lista de áreas, para a faixa recomendada.
//!
//! A folga segura é a mesma que o Exile-UI usa para o PoE 2: `3 + nível/16`.

use crate::data::AreaInfo;

/// Como está o nível do personagem em relação à área.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LevelState {
    /// Falta dado (fora da campanha, em cidade, log sem nível).
    #[default]
    None,
    /// Dentro da folga.
    Ok,
    /// No limite da folga.
    Edge,
    /// Um nível fora da folga, ou um nível acima da área.
    Warn,
    /// Longe demais: devolve pouca experiência, ou é perigoso.
    Danger,
}

/// O que o log sabe sobre o nível agora.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LevelCheck {
    pub char_level: Option<u32>,
    /// Nível da área; `None` em cidade e hideout, onde não há o que comparar.
    pub area_level: Option<u32>,
}

impl LevelCheck {
    /// Quantos níveis o personagem tem a mais (positivo) ou a menos (negativo) que a área.
    pub fn diff(&self) -> Option<i64> {
        let (personagem, area) = (self.char_level?, self.area_level?);
        Some(i64::from(personagem) - i64::from(area))
    }

    /// A cor do indicador.
    pub fn state(&self) -> LevelState {
        let (Some(diferenca), Some(personagem)) = (self.diff(), self.char_level) else {
            return LevelState::None;
        };
        if diferenca > 0 {
            // Acima do nível da área: a experiência cai, mas não é perigoso.
            return if diferenca == 1 {
                LevelState::Warn
            } else {
                LevelState::Danger
            };
        }
        // Abaixo: a folga aceitável cresce com o nível do personagem.
        let folga = 3 + i64::from(personagem / 16) - diferenca.abs();
        match folga {
            folga if folga > 0 => LevelState::Ok,
            0 => LevelState::Edge,
            -1 => LevelState::Warn,
            _ => LevelState::Danger,
        }
    }

    /// `+2`, `-3`, ou vazio quando falta dado.
    pub fn diff_label(&self) -> String {
        match self.diff() {
            None => String::new(),
            Some(diferenca) if diferenca > 0 => format!("+{diferenca}"),
            Some(diferenca) => diferenca.to_string(),
        }
    }

    /// Chave do dicionário que explica o estado.
    pub fn state_key(&self) -> &'static str {
        match self.state() {
            LevelState::None => "level.none",
            LevelState::Ok => "level.ok",
            LevelState::Edge => "level.edge",
            _ if self.diff().unwrap_or(0) > 0 => "level.over",
            _ => "level.under",
        }
    }
}

/// Faixa recomendada da área (`16–18`, ou só `16`); vazio quando a área não tem faixa.
pub fn recommended(area: Option<&AreaInfo>) -> String {
    let Some(area) = area else {
        return String::new();
    };
    let Some(minimo) = area.level_min else {
        return String::new();
    };
    match area.level_max {
        Some(maximo) if maximo != minimo => format!("{minimo}–{maximo}"),
        _ => format!("{minimo}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn check(personagem: u32, area: u32) -> LevelCheck {
        LevelCheck {
            char_level: Some(personagem),
            area_level: Some(area),
        }
    }

    #[test]
    fn sem_dado_nao_diz_nada() {
        let vazio = LevelCheck::default();
        assert_eq!(vazio.state(), LevelState::None);
        assert_eq!(vazio.diff(), None);
        assert_eq!(vazio.diff_label(), "");
        assert_eq!(vazio.state_key(), "level.none");
        // Em cidade o nível da área não vem, então também não diz nada.
        let em_cidade = LevelCheck {
            char_level: Some(20),
            area_level: None,
        };
        assert_eq!(em_cidade.state(), LevelState::None);
    }

    #[test]
    fn acima_do_nivel_da_area() {
        assert_eq!(check(11, 10).state(), LevelState::Warn);
        assert_eq!(check(13, 10).state(), LevelState::Danger);
        assert_eq!(check(11, 10).diff_label(), "+1");
        assert_eq!(check(11, 10).state_key(), "level.over");
    }

    /// No nível 16 a folga passa de 3 para 4: é o degrau do `3 + nível/16`.
    #[test]
    fn a_folga_cresce_com_o_nivel() {
        // Nível 15: folga 3.
        assert_eq!(check(15, 17).state(), LevelState::Ok);
        assert_eq!(check(15, 18).state(), LevelState::Edge);
        assert_eq!(check(15, 19).state(), LevelState::Warn);
        assert_eq!(check(15, 20).state(), LevelState::Danger);
        // Nível 16: folga 4, então o mesmo -3 ainda é tranquilo.
        assert_eq!(check(16, 19).state(), LevelState::Ok);
        assert_eq!(check(16, 20).state(), LevelState::Edge);
    }

    #[test]
    fn mesmo_nivel_e_tranquilo() {
        assert_eq!(check(20, 20).state(), LevelState::Ok);
        assert_eq!(check(20, 20).diff_label(), "0");
        assert_eq!(check(20, 20).state_key(), "level.ok");
    }

    #[test]
    fn abaixo_demais_avisa() {
        assert_eq!(check(80, 90).state(), LevelState::Danger);
        assert_eq!(check(80, 90).state_key(), "level.under");
    }

    #[test]
    fn a_faixa_recomendada_aceita_meio_nivel() {
        let area = |minimo: Option<f64>, maximo: Option<f64>| AreaInfo {
            level_min: minimo,
            level_max: maximo,
            ..AreaInfo::default()
        };
        assert_eq!(recommended(None), "");
        assert_eq!(recommended(Some(&area(None, None))), "");
        assert_eq!(recommended(Some(&area(Some(16.0), None))), "16");
        assert_eq!(recommended(Some(&area(Some(16.0), Some(16.0)))), "16");
        assert_eq!(recommended(Some(&area(Some(16.0), Some(18.0)))), "16–18");
        // Caso real de `g2_2` em `areas.json`. O ponto decimal é o do app em Electron (JavaScript sempre
        // escreve `16.5`), e o porte mantém igual para a saída não divergir.
        assert_eq!(recommended(Some(&area(Some(16.5), Some(17.5)))), "16.5–17.5");
    }
}
