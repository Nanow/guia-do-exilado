// Copyright 2017 Avraham Weinstock
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

// Modificado pelo Guia do Exilado (ver `vendor/LEIA.md`): a ligação com a área de transferência nasce com a
// primeira janela e é uma só para o processo inteiro.

use std::error::Error;
use std::ffi::c_void;
use std::sync::Mutex;

/// A ligação do processo. Fechar uma janela **não** a desfaz: desfazer e refazer é o que derruba a conexão com o
/// Wayland. Só a saída do app a desfaz, pelo [`shutdown`].
static SHARED: Mutex<State> = Mutex::new(State::Unborn);

enum State {
    Unborn,
    Alive(smithay_clipboard::Clipboard),
    Gone,
}

/// Desliga a área de transferência e espera a thread dela acabar. Para a saída do app, antes de a conexão com o
/// Wayland fechar: fechada com a thread de pé, ela usaria memória que já não existe (falha de segmentação).
pub fn shutdown() {
    if let Ok(mut state) = SHARED.lock() {
        *state = State::Gone;
    }
}

pub struct Clipboard {
    _private: (),
}

/// Faz alguma coisa com a ligação, se ela está de pé.
fn with<T>(act: impl FnOnce(&mut smithay_clipboard::Clipboard) -> T) -> Result<T, Box<dyn Error>> {
    match SHARED.lock() {
        Ok(mut state) => match &mut *state {
            State::Alive(clipboard) => Ok(act(clipboard)),
            State::Unborn | State::Gone => Err("a área de transferência está desligada".into()),
        },
        Err(_) => Err("a área de transferência caiu".into()),
    }
}

impl Clipboard {
    /// # Safety
    ///
    /// O `display` tem de viver até o [`shutdown`]: a ligação que nasce aqui não é desfeita antes.
    pub unsafe fn connect(display: *mut c_void) -> Clipboard {
        // Já na primeira janela, e não no primeiro uso: a ligação só copia e cola depois de ver o teclado
        // entrar na janela, e uma que nasce junto com o `Ctrl+C` perderia esse primeiro `Ctrl+C` em silêncio.
        if let Ok(mut state) = SHARED.lock() {
            if matches!(*state, State::Unborn) {
                // SAFETY: quem chamou garante o `display`, pelo contrato desta função.
                *state = State::Alive(unsafe { smithay_clipboard::Clipboard::new(display) });
            }
        }
        Clipboard { _private: () }
    }

    pub fn read(&self) -> Result<String, Box<dyn Error>> {
        Ok(with(|clipboard| clipboard.load())??)
    }

    pub fn read_primary(&self) -> Result<String, Box<dyn Error>> {
        Ok(with(|clipboard| clipboard.load_primary())??)
    }

    pub fn write(&mut self, data: String) -> Result<(), Box<dyn Error>> {
        with(|clipboard| clipboard.store(data))
    }

    pub fn write_primary(&mut self, data: String) -> Result<(), Box<dyn Error>> {
        with(|clipboard| clipboard.store_primary(data))
    }
}
