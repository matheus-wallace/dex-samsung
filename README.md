# Investigação do Samsung DeX para Ubuntu

## Estado em 2026-12-01

Análise estática do instalador Windows 2.4.1.27, com REA 7.0.0 e Hopper.
Não houve execução do DeX nem envio de mensagens ao telefone. A compatibilidade
com o protocolo antigo de PC permanece desconhecida. O S24 Ultra foi conectado
e consultado por ADB, com seleção explícita do aparelho, sem usar o emulador.

## Artefatos

- Instalador original: `~/Downloads/SamsungDeXSetupWin.exe`.
- SHA-256: `d5c96fd88b2758ceb806e0d2a1efdd5580b295bf1a563fc82b93e3548195058a`.
- Biblioteca analisada: `named/NativeSamsungDexFramework.dll`.
- SHA-256: `4760e7469411c0ff1515ac553e1aa39c6c277228407a2d842362d7bafffa913c`.
- `installer/`: CAB externo e MSI extraídos sem executar o instalador.
- `payload/`: conteúdos do CAB do MSI, com os identificadores originais.
- `named/`: cópias identificadas por metadados PE; não é uma instalação completa.
- `payload-index.json` e `export-names.json`: correspondência de identificadores.
- `rea-evidence.json`: evidências iniciais; `rea-protocol-evidence.json`: continuidade.

## Achados verificados

Endereços virtuais na biblioteca indicada, válidos para este hash:

| Rotina / local | Observação |
| --- | --- |
| `0x100173c0` | Construtor de SocketManager recebe a porta como argumento |
| chamada em `0x10013aad` | Controlador de eventos usa `0x786e` = 30830 |
| chamada em `0x1000a469` | Controlador de arquivos começa em `0x786f` = 30831 |
| `0x10017610` | Monta e executa `adb.exe forward tcp:%d tcp:%d` |
| chamada em `0x10017bd1` | Conexão TCP solicita o encaminhamento da porta |
| `0x10003f70` | requestConfirmConnected constrói mensagem `03 04 00 05 00` |
| rotina contendo `0x100027b9` | onReceiveListener lê versão, opcode e tamanho big-endian dos quatro primeiros bytes |
| `0x100038d0` | sendKeyboardEvent constrói opcode `0x15`, tamanho 11 |
| `0x10003af0` | sendMouseEvent constrói opcode `0x14`, tamanho 14, campos X/Y big-endian |
| rotina contendo `0x1001857e` | connectAsClient possui caminhos secured/non-secured KMS |

O campo seguinte ao cabeçalho é zero nessas mensagens; seu significado permanece
desconhecido. Não o tratar como autenticação. Na confirmação há uma alocação de
seis bytes com gravação adicional no offset 5, mas a tarefa de envio declara
cinco bytes; o codec conserva apenas os cinco declarados. O laço de envio foi acompanhado até send_packet (`0x100110b0`), que chama
`send` ou `sendto` com o buffer e tamanho recebidos. Isso reforça o layout
estático; ainda não constitui um pacote observado na rede.

A verificação de byte order e offsets foi complementada com `objdump`, ferramenta
de shell independente; esses resultados não são apresentados como evidência REA.
O pseudocódigo do Hopper mistura inferências de tipos e offsets, portanto não
deve ser traduzido literalmente como C.

O executável SamsungDeX.exe importa FFmpeg (avcodec, avformat, avutil,
swscale, swresample) e ss_conn_lib2.dll. A biblioteca de conectividade exporta
ConnlibDeviceOpen, ConnlibConnectionOpen e consulta de IP/porta. Isso não
estabelece que vídeo ou a sessão inteira possam ser substituídos só por ADB.

## Código inicial

O crate Rust `dex-protocol` (`src/lib.rs`) codifica somente os formatos reconstruídos,
sem rede ou dependências externas, usando apenas a biblioteca padrão. Os testes em
`tests/protocol.rs` confrontam layouts com as gravações observadas em assembly;
não são validação contra um dispositivo nem um cliente DeX funcional.

```bash
cd /home/matheus-pereira/dev-workspace/dex-research
cargo test --offline
```

Para compilar no host são necessários Rust/Cargo e um linker C (por exemplo,
`cc` fornecido por `build-essential` no Ubuntu). Rust foi instalado via rustup,
com perfil mínimo, em `~/.cargo/bin`; para disponibilizá-lo no terminal atual:
`source ~/.cargo/env`. O host ainda não possui `cc`. Os testes podem rodar com
o ambiente completo da imagem oficial Rust:

```bash
docker run --rm --user "$(id -u):$(id -g)" \
  -v "$PWD:/work" -w /work rust:1.100.1 cargo test --offline
```

Validação realizada: 18 testes passaram em Docker com Rust 1.100.1.
`cargo fmt --check` e `cargo clippy --offline --all-targets -- -D warnings`
também passaram.

A implementação foi migrada de Python para Rust. As mensagens fixas usam arrays
de tamanho conhecido e o codificador genérico rejeita frames maiores que o campo
de comprimento de 16 bits. Versões e opcodes desconhecidos são preservados na
decodificação. Coordenadas são campos de 32 bits; valores negativos podem ser
fornecidos como `valor_i32 as u32`, preservando os bits originais.

## Diagnóstico no S24 Ultra

O binário Rust `dex-diagnose` foi compilado e executado no host contra o aparelho
real. Ele exige `--serial` explícito e usa apenas consultas ADB. Não configura
encaminhamentos, não envia pacotes do protocolo nem altera configurações.
O relatório sanitizado está em `device-report.txt`; a saída omite o número de
série, endereços de rede e outros apps instalados.

```bash
./target/debug/dex-diagnose --serial SERIAL_DO_CELULAR \
  --adb /home/matheus-pereira/Android/Sdk/platform-tools/adb
```

Resultado em 2026-12-01:

- Modelo SM-S928B; Android 17; SDK 37; propriedade One UI `90000`.
- Build `S928BXXS6EZJ1`.
- Recursos `freeform_window_management` e `activities_on_secondary_displays`
  anunciados pelo sistema.
- Um único display (interno) ativo no momento da consulta.
- Portas TCP 30830 e 30831 sem listeners nas tabelas IPv4 e IPv6 consultadas.
  Isso descreve o estado atual e não prova remoção definitiva dos serviços.
- Serviço Binder `desktopmode` não encontrado.
- `wm shell help` anuncia uma seção `desktopmode` com operações de desktops.
  Consultas `canCreateDesk 0` e `getActivateDeskId 0`, embora anunciadas, retornaram
  `Not implemented` e `Invalid command`, respectivamente. Help não comprova
  funcionamento de cada operação.
- Pacotes contendo os nomes antigos desktop/dex/sidesync não apareceram nem na
  listagem `pm list packages -u`. Isso não exclui implementação dentro de outros
  pacotes/frameworks. Smart Mirroring e Audio Mirroring estão presentes.

Esses achados separam o protocolo legado reconstruído do ambiente desktop atual.
Ainda faltam inicialização de sessão, display externo/virtual e vídeo/áudio.

## Prova inicial de desktop virtual — validada no S24

O scrcpy oficial 5.0.1 criou uma tela 1920x1080/160 independente da tela interna.
O sistema iniciou automaticamente
`com.sec.android.app.launcher/com.honeyspace.dexservice.SecondaryLauncher` nela.
A captura mostrou barra de tarefas e menu de aplicativos da Samsung.
Após aplicar `wm set-display-windowing-mode -d ID 5` somente na tela virtual,
as tarefas da Calculadora e das Configurações foram confirmadas em modo freeform.
Os IDs variaram entre 6, 7 e 8; nunca devem ser fixos no cliente.

O cliente confirmou `Renderer: software`, `Video decoding: software` e
`Texture: 1920x1080`. A aceleração automática tentou VA-API e falhou neste host;
a sessão estável usa `--hwdec=disabled --render-driver=software`.
Áudio foi habilitado na segunda sessão sem erro de inicialização observado,
mas reprodução audível, latência e controles do PC ainda requerem confirmação
do usuário. O clipboard automático foi desabilitado para este teste.

O inicializador `src/bin/dex-desktop.rs`, escrito em Rust, coordena scrcpy/ADB:
exige seleção explícita do aparelho, obtém os IDs antes/depois da criação,
recusa seleção ambígua e confirma o modo freeform na tela nova. O backend de
vídeo/áudio e entrada ainda é o scrcpy, não o codec legado reconstruído.

```bash
cd /home/matheus-pereira/dev-workspace/dex-research
./target/debug/dex-desktop --serial SERIAL_DO_CELULAR \
  --adb /home/matheus-pereira/Android/Sdk/platform-tools/adb
```

O inicializador foi executado no S24: criou o display 8 e confirmou freeform.
Um teste limitado por `timeout` encerrou o grupo com interrupção e posterior
kill forçado (exit 137); a consulta seguinte confirmou a remoção do display 8.
Isso valida limpeza após desconexão forçada, não tratamento gracioso de sinais
no inicializador. A sessão interativa anterior, display 7, foi mantida até seu
limite de cinco minutos. Fechar a janela encerra a sessão do scrcpy e remove a
tela virtual. O modo da tela interna não foi alterado.

Artefatos locais: `virtual-display-software.log`, `rust-desktop-launch.log` e
`virtual-display*.png`. As capturas podem mostrar apps instalados; não publicar
esses arquivos como material de exemplo sem revisão.

Scrcpy obtido da release oficial:
https://github.com/Genymobile/scrcpy/releases/tag/v5.0.1

Arquivo `tools/scrcpy-linux-x86_64-v5.0.1.tar.gz`, SHA-256 verificado contra
a documentação oficial:
`9f969d30cc574816077edecda65719c1c70b0aee1df1ba5fa00779ac07b8fd6e`.

## Refinamentos: desktop nativo e fluidez

O teste inicial exibiu o launcher secundário, mas a tela não estava registrada
como desktop externo no gerenciador de janelas. Forçar freeform não criava um
workspace completo: faltavam decorações de janela e Recentes não mostrava cards.

Foi compilado o servidor Android do scrcpy 5.0.1 com a correção da PR upstream
#7055 (commit `ce241c2876219a585b78e04c96a1679cf2f20741`):
https://github.com/Genymobile/scrcpy/pull/7055

Em Android 17+, ela usa `VIRTUAL_DISPLAY_FLAG_ALLOWS_CONTENT_MODE_SWITCH` em vez
de `SHOULD_SHOW_SYSTEM_DECORATIONS` e omite `OWN_CONTENT_ONLY`. Assim o sistema
pode reconhecer a tela como elegível para desktop. A mudança foi aplicada
somente ao backend temporário do scrcpy; não houve root ou alteração de flags
persistentes no telefone.

Validação no S24:

- `desktopExternalDisplayIds=[10]`, workspace criado (`numOfDesks=1`) e app
  registrado em `activeTasks`, `visibleTasks` e `freeformTasksInZOrder`.
- Calculadora com barra de título, minimizar, maximizar e fechar.
- Toque em Recentes mostrou o card Desktop 1 com a Calculadora.
- Home saiu de Recentes no teste com a Calculadora, mas testes posteriores
  reproduziram travamento com a lista vazia. A recuperação local abaixo trata
  esse caso; a correção upstream sozinha não resolveu toda a navegação.
- O inicializador Rust atualizado abriu o display 11 como desktop nativo sem
  chamar `wm set-display-windowing-mode` nesse Android.

Um relato semelhante, ainda aberto no upstream:
https://github.com/Genymobile/scrcpy/issues/7189

### Perfis atuais

| Perfil | Resolução / DPI | Limite FPS | Bitrate | Renderização |
| --- | --- | --- | --- | --- |
| `smooth` (padrão) | adaptativa, inicia em 1920x1080 / 160 | 60 | 28 Mbps | OpenGL |
| `light` | 1600x900 / 160 | 60 | 8 Mbps | OpenGL |
| `performance` | 1280x720 / 160 | 60 | 6 Mbps | OpenGL |
| `compatibility` | 1920x1080 / 160 | 30 | 8 Mbps | Software |

`smooth`, `light` e `performance` tentam decodificação acelerada. O perfil
`performance` processa 56% menos pixels por quadro que 1080p. Neste host faltavam
`intel-media-va-driver` e `libigdgmm12`; os pacotes oficiais Ubuntu foram
baixados por APT e extraídos em `tools/vaapi`, sem instalação global. O
inicializador passa LIBVA/LD_LIBRARY_PATH somente ao processo filho.
Pacotes usados: `intel-media-va-driver 26.1.2+dfsg1-1` e
`libigdgmm12 22.9.0+ds1-1`. Os avisos iniciais de VA-API eram falta de driver,
não evidência de que aceleração era incompatível com o computador.

O log da sessão final confirmou `Renderer: opengl`, `Interop: vaapi`,
`Video decoding: vaapi` e `Texture (VA-API): 1920x1080`.
O teste anterior com OpenGL/decodificação software alcançou 56 FPS em movimento.
Isso não é um benchmark controlado de latência, CPU ou ganho percentual.
FPS baixo em cena estática é normal; 60 é um teto, não uma promessa constante.
No perfil `smooth`, a tela virtual acompanha o tamanho da janela. O Android
redesenha a interface nessa resolução, o que evita reduzir uma imagem de 1080p
para exibir numa janela menor. Os outros perfis mantêm as resoluções da tabela.
A fila de vídeo fica desligada por padrão para reduzir a latência de interação.
A opção **Suavizar vídeo (8 ms)** no menu do GNOME adiciona uma fila curta para
regularizar a entrega dos quadros. O perfil `smooth` preserva a resolução
solicitada se o encoder precisar tentar novamente. O servidor pede um novo quadro-chave nos
primeiros quadros da tela virtual para renovar a imagem quando o desktop aparece.
No S24, H.264 a 28 Mbps manteve VA-API e cerca de 60 FPS durante a rolagem.
Em uma comparação dos primeiros quadros com a captura direta, a média de SSIM
após o fundo aparecer passou de 0,989 com 16 Mbps para 0,993 com o ajuste.

```bash
# Abrir a sessão refinada
./target/debug/dex-desktop --serial SERIAL_DO_CELULAR \
  --adb /home/matheus-pereira/Android/Sdk/platform-tools/adb --print-fps

# Reduzir a resolução para aliviar processamento
./target/debug/dex-desktop --serial SERIAL_DO_CELULAR \
  --adb /home/matheus-pereira/Android/Sdk/platform-tools/adb --profile light
```

`--software-decode` desliga a decodificação acelerada sem desligar OpenGL.
`--no-audio` permite testar somente vídeo. `--server PATH` seleciona outro
backend explicitamente. Em API 37+ o padrão exige o servidor corrigido em
`tools/scrcpy-android17-build/scrcpy-server` e confirma o registro da tela no
gerenciador desktop; não substitui silenciosamente isso por freeform forçado.

Se surgir um seletor de Home, escolher **One UI Home → Just once** evita gravar
uma escolha permanente. A sessão refinada fica aberta até fechar sua janela;
não possui mais o limite de cinco minutos dos primeiros testes.

### Reprodução do build Android

O cliente/orquestrador continua em Rust. O backend Android do scrcpy é Java,
compilado com o SDK local; ele não é uma implementação Rust do transporte.

Arquivos de entrada, já presentes em `tools/`:

- Source tarball oficial v5.0.1, SHA-256
  `a24b996ac23d0f674d3237c00b39a97829d8acbe9e1657a6c216fd51ea488ee5`.
- Patch upstream #7055, SHA-256
  `5f04b0e03d4ddc70bfde4b56f2b009203ee02778cb78ca38606c6a9dd58c85c7`.

```bash
bash tools/build-android17-server.sh
```

O script verifica os hashes, extrai em uma pasta temporária, aplica também
`backend/controller-recents-recovery.patch` e inclui `backend/RecentsRecovery.java`.
Compila com Java e SDK existentes. Mantém a licença upstream no arquivo fonte original. Os
hashes fixam os bytes usados nesta investigação; não são assinaturas digitais.
Backend compilado neste ambiente: SHA-256
`04a213fbb541224389924043586dae9380a29d428e7fde67e2fd0d10275e4623`.

Logs/capturas de validação: `refinement-android17.log`, `refined-session.log`,
`refinement-patched-app.png`, `refinement-patched-recents.png` e
`refinement-patched-home-from-recents.png`.

## Releases automáticas

O GitHub Actions publica o instalador `.deb`, o arquivo `.tar.gz` e os
respectivos checksums SHA-256 na aba **Releases**. O fluxo compila o cliente
Rust e inclui o servidor Android que estiver versionado no commit da tag.

Com as mudanças já no GitHub, crie e envie uma tag no commit que quer lançar:

```bash
git tag -a v0.1.0-preview2 -m "DeX Ubuntu v0.1.0-preview2"
git push origin v0.1.0-preview2
```

Tags com sufixo, como `v0.1.0-preview2`, viram prévias. Tags como `1.0.1` e
`v1.0.1` geram uma release estável. A tag deve apontar para um commit que
já inclua o fluxo e os arquivos do instalador.

## Instalação local e conexão USB automática

O instalador copia os três executáveis Rust para `~/.local/bin`, o backend,
scrcpy e drivers locais para `~/.local/share/dex-ubuntu`, e registra
`~/.config/systemd/user/dex-ubuntu.service`. O atalho **DeX Ubuntu** aparece
no menu de aplicativos e reinicia o serviço para abrir uma nova sessão.

Depois do build release dos binários e do backend Android:

```bash
bash install-user.sh SERIAL_DO_CELULAR "$HOME/Android/Sdk/platform-tools/adb"
systemctl --user start dex-ubuntu.service
```

O serviço fica habilitado para a sessão gráfica do usuário e consulta o ADB a
cada segundo. Abre apenas o serial configurado, conectado por USB e autorizado
para depuração; ignora emuladores, dispositivos Wi-Fi e outros telefones.
O S24 desta máquina já está autorizado. Não instala regras udev nem exige root.
A detecção inicial com o telefone conectado abriu o desktop nativo no display 12.
A retirada e reinserção física do cabo ainda precisam de validação do usuário.

Ao fechar a janela, o observador continua ativo sem reabri-la imediatamente.
Reconectar o cabo ou abrir **DeX Ubuntu** pelo menu permite iniciar novamente.
Ao perder a conexão, o observador encerra o grupo de processos daquela sessão.
São três testes do filtro/latch USB, dentro dos 18 testes Rust aprovados.

Em **Vídeo e áudio** no painel do GNOME, é possível escolher o perfil, desligar
o áudio ou a decodificação por GPU e registrar o FPS no log do serviço.
As escolhas valem na próxima conexão. **Abrir / reconectar DeX** reaplica
as preferências imediatamente.

No Samsung com Android 17, o servidor usa uma cópia em memória do wallpaper
estático da tela inicial como fundo da tela virtual. A imagem mantém a
proporção e é centralizada sem ampliação. Se ela for estreita demais para
preencher a tela, o espaço restante fica preto. O fundo é atualizado ao
reconectar. Papéis de parede animados não são reproduzidos.

```bash
# Consultar / parar / desabilitar a abertura automática
systemctl --user status dex-ubuntu.service
journalctl --user -u dex-ubuntu.service -n 40 --no-pager
systemctl --user stop dex-ubuntu.service
systemctl --user disable --now dex-ubuntu.service
```

### Transferir arquivos por USB

Com o celular conectado e desbloqueado, abra as opções USB no Android e
selecione **Transferência de arquivos**. Se aparecer um pedido de acesso aos
dados, toque em **Permitir**. No menu do DeX Ubuntu no GNOME, clique em
**Arquivos do celular**. O mesmo atalho aparece no menu de contexto do ícone
do DeX Ubuntu na lista de aplicativos.

No app Arquivos, abra o armazenamento do celular. Copie ou arraste arquivos
e pastas nos dois sentidos. No Android, fotos da câmera geralmente ficam em
`DCIM/Camera`, e arquivos baixados ficam em `Download`. O atalho usa o
suporte MTP do GNOME e funciona com o desktop do DeX fechado.

### Recuperação de Recentes no S24 / One UI 9

A One UI pode manter mesas vazias de telas virtuais removidas e atingir o
limite de mesas, desabilitando o botão **+**. O cliente registra os IDs das
telas que criou durante o boot do telefone e, ao fechar ou reconectar, remove
apenas mesas vazias e sem nome cujas telas já foram desconectadas.

Foi reproduzida uma `com.android.quickstep.RecentsActivity` que permanecia na
tela secundária mesmo após Home e Voltar. O backend local agora aguarda 200 ms
após essas ações e remove somente a tarefa dessa tela de Recentes, caso ainda
exista. Não remove tarefas dos aplicativos nem da tela principal do telefone.
Isso é uma recuperação local do cliente, não uma correção do launcher Samsung.

A recuperação atua somente em Samsung com Android 17+ e na tela virtual criada
pelo cliente. Cobre teclas Home/Voltar e os cliques na área desses botões do
layout Samsung de três botões testado (coordenadas em dp). Outros layouts,
ordens de botões personalizadas e gestos não estão validados.

O mesmo método de recuperação foi executado pelo `app_process` no S24 real e
confirmou a remoção da tela travada. A sessão instalada já contém os hooks de
entrada; o teste final do clique pelo usuário continua necessário. O log de
sucesso é `Dismissed stuck Samsung overview on display ...`.

## Próximas verificações

1. Completar o mapeamento de ações, resolução e negociação de versão do canal de eventos.
2. Descobrir inicialização, transporte de vídeo/áudio e negociação em SamsungDeX.exe
   e ss_conn_lib2.dll; manter o protocolo de eventos separado do transporte visual.
3. Validar com o usuário teclado, mouse, áudio e latência do backend scrcpy.
4. Melhorar ciclo de vida e seleção de dispositivo no inicializador Rust;
   separar a alternativa scrcpy da investigação do protocolo legado.
5. Ampliar o protótipo somente com base em mensagens e comportamento demonstrados.
