use super::layout::*;
use super::pool::Pool;
use super::renderer::Renderer;
use super::voice::VoiceType;

/// The receiver's state that its answers depend on. One owner: the `MailboxPeer` of a board in link mode.
#[derive(Clone, Debug)]
pub struct PeerWireModel {
    pub(super) geo: Geometry,
    pub(super) booted: bool,
    pub(super) types: Vec<VoiceType>,
    pub(super) pool: Pool,
    pub(super) renderer: Renderer,
}

impl PeerWireModel {
    pub fn new(geo: Geometry) -> Self {
        Self {
            geo,
            booted: false,
            types: vec![VoiceType::default(); geo.voice_types as usize],
            pool: Pool::new(geo),
            renderer: Renderer::default(),
        }
    }

    /// One audio frame of the receiver (`peer_audio_frame`): the boot record the first time, then the heartbeat, then the command MAIN has
    /// posted, if any. A request the model cannot answer is an error and leaves the mailbox as MAIN wrote it.
    pub fn frame(&mut self, w: &mut dyn WireWindow) -> Result<(), PeerWireError> {
        if !self.booted {
            self.boot(w);
        }
        w.set_word(word::HEARTBEAT, w.word(word::HEARTBEAT).wrapping_add(1));
        // `publish_playhead` for a track whose voice does not run: no position, under the generation of MAIN's selection
        w.set_word(
            word::PLAYHEAD,
            w.word(word::PLAYHEAD_SELECT) & PLAYHEAD_GENERATION_MASK,
        );
        let request = w.word(word::REQUEST);
        if request == w.word(word::RESPONSE) {
            return Ok(());
        }
        let result = self.command(w)?;
        self.pool.commit();
        w.set_word(word::RESULT, result as u32);
        w.set_word(word::RENDERER_GENERATION, self.renderer.generation_word());
        w.set_word(word::RESPONSE, request);
        Ok(())
    }

    /// The first frame: the state area is cleared, the epoch goes in before the version word (a reader that sees the version sees the epoch).
    fn boot(&mut self, w: &mut dyn WireWindow) {
        for index in [
            word::REQUEST,
            word::RESPONSE,
            word::HEARTBEAT,
            word::PLAYHEAD_SELECT,
            word::PLAYHEAD,
        ] {
            w.set_word(index, 0);
        }
        for index in [
            word::VOICE_TYPES,
            word::VOICE_STARTS,
            word::RENDERER_GENERATION,
        ] {
            w.set_word(index, 0);
        }
        w.set_word(word::EPOCH, BOOT_EPOCH);
        w.set_word(word::VERSION, VERSION);
        self.booted = true;
    }

    fn command(&mut self, w: &mut dyn WireWindow) -> Result<i32, PeerWireError> {
        let number = w.word(word::COMMAND);
        let Some(command) = Command::from_number(number) else {
            return Err(PeerWireError(format!(
                "command {number} (request {}) is not one of enum PeerAudioCommand of wire version 9; the real receiver would answer INVALID",
                w.word(word::REQUEST)
            )));
        };
        Ok(match command {
            // the renderer slots keep the receiver's bookkeeping and answers; no frame calls a staged renderer (wire.h)
            Command::WriteRenderer => self.renderer.write(
                w.word(word::GENERATION),
                w.word(word::OFFSET),
                w.word(word::COUNT),
            ),
            Command::ActivateRenderer => self.renderer.activate(
                w.word(word::GENERATION),
                w.word(word::OFFSET),
                w.word(word::COUNT),
            ),
            Command::RetireRenderer => self.renderer.retire(w.word(word::GENERATION)),
            Command::Stats => {
                // the counters of VOICE_COUNT and the guard: nothing runs here, so all zero
                for i in 0..2 + 6 * self.geo.voice_types as usize {
                    w.set_word(word::PCM + i, 0);
                }
                REPLY_OK
            }
            Command::VoiceWrite
            | Command::VoiceInstall
            | Command::VoiceRetire
            | Command::VoiceCount => self.voice_command(command, w),
            _ => self.pool_command(command, w),
        })
    }
}
