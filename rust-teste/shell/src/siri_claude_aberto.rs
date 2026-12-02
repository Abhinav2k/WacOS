// ---- o Claude Code aberto entre as perguntas da Ilha (02/12/2026: "tem como ser mais rápido as respostas?"). Abrir o
// "claude -p" a cada pergunta custava ~2-3 s só para o app subir; aberto com --input-format/--output-format stream-json
// ele recebe uma mensagem por linha e responde na hora (medido: 6,0 s abrindo -> 2,7-3,9 s aberto). Ele também guarda a
// conversa sozinho: a primeira mensagem leva as instruções e o histórico; as seguintes, só a hora e a pergunta nova.
// Abre de novo quando o comando muda (modelo, modo agente), quando a conversa da Ilha recomeça (5 min parada) ou quando
// cai. Fica num Job Object: fecha junto com o Shell. Incluído no siri.rs.

struct ClaudeAberto {
    cmd: String,
    ch: std::process::Child,
    entrada: std::process::ChildStdin,
    rx: std::sync::mpsc::Receiver<String>,
    usado: u64,
}
static CLAUDE: Mutex<Option<ClaudeAberto>> = Mutex::new(None);
static CLAUDE_JOB: Mutex<isize> = Mutex::new(0);
fn agora_ms() -> u64 {
    unsafe { comum::windows::Win32::System::SystemInformation::GetTickCount64() }
}
fn claude_abre(cmd: &str) -> Option<ClaudeAberto> {
    use std::io::BufRead;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    let dir = std::env::temp_dir().join("WacOS-Siri");
    let _ = std::fs::create_dir_all(&dir);
    let mut ch = std::process::Command::new("cmd.exe")
        .raw_arg(format!("/d /c {cmd} --input-format stream-json --output-format stream-json --verbose"))
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .ok()?;
    unsafe {
        use comum::windows::Win32::System::JobObjects::*;
        let mut j = CLAUDE_JOB.lock().unwrap();
        if *j == 0 {
            if let Ok(h) = CreateJobObjectW(None, PCWSTR::null()) {
                let mut li = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                li.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let _ = SetInformationJobObject(h, JobObjectExtendedLimitInformation, &li as *const _ as *const std::ffi::c_void, std::mem::size_of_val(&li) as u32);
                *j = h.0 as isize;
            }
        }
        if *j != 0 {
            let _ = AssignProcessToJobObject(HANDLE(*j as *mut std::ffi::c_void), HANDLE(ch.as_raw_handle()));
        }
    }
    let entrada = ch.stdin.take()?;
    let saida = ch.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(saida).lines() {
            let Ok(l) = l else { break };
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    Some(ClaudeAberto { cmd: cmd.to_string(), ch, entrada, rx, usado: agora_ms() })
}
fn claude_fecha() {
    if let Some(mut c) = CLAUDE.lock().unwrap().take() {
        let _ = c.ch.kill();
    }
}
/// pergunta ao Claude Code aberto. instr = as instruções da primeira mensagem; pergunta = o prompt inteiro (com o
/// histórico); None = não deu (o chamador usa o jeito de antes)
fn claude_pergunta(cmd: &str, instr: &str, pergunta: &str, cancel: &dyn Fn() -> bool, limite_s: u64) -> Option<(String, bool)> {
    use std::io::Write;
    let mut g = CLAUDE.lock().unwrap();
    let vivo = |c: &mut ClaudeAberto| matches!(c.ch.try_wait(), Ok(None));
    // a conversa da Ilha recomeça depois de 5 min parada: o Claude aberto também
    let serve = g.as_mut().is_some_and(|c| c.cmd == cmd && vivo(c) && agora_ms() - c.usado < 5 * 60000);
    let nova = !serve;
    if nova {
        if let Some(mut c) = g.take() {
            let _ = c.ch.kill();
        }
        let t0 = agora_ms();
        *g = Some(claude_abre(cmd)?);
        log!("siri: Claude Code aberto ({} ms)", agora_ms() - t0);
    }
    let c = g.as_mut()?;
    // a primeira leva tudo; as seguintes, a hora de agora e só a fala nova (ele já tem o resto)
    let texto = if nova {
        format!("{instr}{pergunta}")
    } else {
        let ultima = pergunta.rsplit("User: ").next().unwrap_or(pergunta).trim();
        format!("[{}]\nUser: {ultima}", contexto())
    };
    let linha = format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{}}}}}\n", sr::jstr(&texto));
    if c.entrada.write_all(linha.as_bytes()).and_then(|_| c.entrada.flush()).is_err() {
        *g = None;
        return None;
    }
    let t0 = agora_ms();
    loop {
        match c.rx.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(l) => {
                if l.contains("\"type\":\"result\"") {
                    c.usado = agora_ms();
                    let erro = l.contains("\"is_error\":true");
                    let r = sr::jle(&l, "result", 0).map(|x| x.0).unwrap_or_default();
                    log!("siri: Claude Code (aberto) respondeu em {} ms{}", agora_ms() - t0, if erro { " (erro)" } else { "" });
                    if r.is_empty() {
                        return None;
                    }
                    return Some((r, erro));
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if cancel() {
                    // outra pergunta ou a Ilha fechou: a resposta em andamento não serve mais
                    let _ = c.ch.kill();
                    *g = None;
                    return Some((String::new(), true));
                }
                if agora_ms() - t0 > limite_s * 1000 {
                    let _ = c.ch.kill();
                    *g = None;
                    return Some((tr("O app demorou demais para responder."), true));
                }
            }
            Err(_) => {
                *g = None;
                return None; // caiu
            }
        }
    }
}
/// o teste sem voz: --teste-ia=<pergunta> faz três perguntas seguidas pelo caminho da Ilha e grava os tempos em
/// %TEMP%\wacos-teste-ia.txt
pub fn teste_ia(q: &str) -> i32 {
    let mut s = String::new();
    for (k, p) in [q, "e em inglês?", "obrigado"].iter().enumerate() {
        let t0 = agora_ms();
        let (r, erro) = pergunta_ilha("You are a voice assistant. Answer in one short sentence.", &format!("User: {p}"));
        s += &format!("#{} {} ms{}: {}\r\n", k + 1, agora_ms() - t0, if erro { " (erro)" } else { "" }, r);
    }
    claude_fecha();
    let _ = std::fs::write(std::env::temp_dir().join("wacos-teste-ia.txt"), s);
    0
}
