import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

const SERVICE = 'dex-ubuntu.service';
const PROFILES = [
    ['smooth', '1080p · até 60 FPS'],
    ['light', '900p · até 60 FPS · leve'],
    ['performance', '720p · até 60 FPS · desempenho'],
    ['compatibility', '1080p · até 30 FPS · compatibilidade'],
];
const SWITCHES = [
    ['DEX_AUDIO', 'Áudio do celular', true],
    ['DEX_HARDWARE_DECODE', 'Decodificar vídeo pela GPU', true],
    ['DEX_VIDEO_SMOOTHING', 'Suavizar vídeo (8 ms)', false],
    ['DEX_PRINT_FPS', 'Registrar FPS no log', false],
];

export default class DexUbuntuExtension extends Extension {
    enable() {
        this._indicator = new PanelMenu.Button(0.0, 'DeX Ubuntu');
        this._icon = new St.Icon({
            gicon: new Gio.FileIcon({file: this.dir.get_child('dex.png')}),
            style_class: 'system-status-icon',
        });
        this._indicator.add_child(this._icon);

        this._status = new PopupMenu.PopupMenuItem('Verificando serviço…', { reactive: false });
        this._indicator.menu.addMenuItem(this._status);
        this._indicator.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._indicator.menu.addAction('Abrir / reconectar DeX', () => this._run('restart'));
        this._indicator.menu.addAction('Parar DeX', () => this._run('stop'));
        this._indicator.menu.addAction('Iniciar observador USB', () => this._run('start'));
        this._indicator.menu.addAction('Arquivos do celular', () => this._openPhoneFiles());
        this._addSettings();
        this._indicator.accessible_name = 'DeX Ubuntu';
        Main.panel.addToStatusArea('dex-ubuntu', this._indicator);
        this._refresh();
        this._timer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 3, () => {
            this._refresh();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _addSettings() {
        this._settingsFile = Gio.File.new_for_path(GLib.build_filenamev([
            GLib.get_home_dir(), '.config', 'dex-ubuntu', 'session.conf',
        ]));
        const settings = new PopupMenu.PopupSubMenuMenuItem('Vídeo e áudio');
        this._indicator.menu.addMenuItem(settings);
        this._profiles = PROFILES.map(([id, label]) => [
            id, settings.menu.addAction(label, () => this._saveSetting('DEX_PROFILE', id)),
        ]);
        settings.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._switches = SWITCHES.map(([key, title, enabled]) => {
            const item = new PopupMenu.PopupSwitchMenuItem(title, enabled);
            const handler = item.connect('toggled', (_, active) =>
                this._saveSetting(key, active ? 'on' : 'off'));
            settings.menu.addMenuItem(item);
            return {key, enabled, item, handler};
        });
        settings.menu.addMenuItem(new PopupMenu.PopupMenuItem('Vale na próxima conexão', {reactive: false}));
        this._indicator.menu.connect('open-state-changed', (_, open) => {
            if (!open)
                return;
            try {
                this._showSettings(this._readSettings().lines);
            } catch (error) {
                Main.notifyError('DeX Ubuntu', `Não foi possível ler as configurações: ${error.message}`);
            }
        });
    }

    _readSettings() {
        try {
            const [, contents, etag] = this._settingsFile.load_contents(null);
            return {lines: new TextDecoder().decode(contents).split('\n'), etag};
        } catch (error) {
            if (!error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND))
                throw error;
            return {lines: [], etag: null};
        }
    }

    _showSettings(lines) {
        const values = new Map();
        for (const line of lines) {
            const separator = line.indexOf('=');
            if (separator >= 0)
                values.set(line.slice(0, separator).trim(), line.slice(separator + 1).trim());
        }
        const savedProfile = values.get('DEX_PROFILE');
        const profile = PROFILES.some(([id]) => id === savedProfile) ? savedProfile : 'smooth';
        for (const [id, item] of this._profiles)
            item.setOrnament(id === profile ? PopupMenu.Ornament.DOT : PopupMenu.Ornament.HIDDEN);
        for (const {key, enabled, item, handler} of this._switches) {
            const saved = values.get(key);
            const supported = key !== 'DEX_HARDWARE_DECODE' || profile !== 'compatibility';
            item.setSensitive(supported);
            GObject.signal_handler_block(item, handler);
            try {
                item.setToggleState(supported && (saved === 'on' || (saved !== 'off' && enabled)));
            } finally {
                GObject.signal_handler_unblock(item, handler);
            }
        }
    }

    _saveSetting(key, value) {
        let previous;
        try {
            const {lines, etag} = this._readSettings();
            previous = lines;
            const next = lines.filter(line => line.split('=', 1)[0].trim() !== key);
            while (next.at(-1) === '')
                next.pop();
            next.push(`${key}=${value}`);
            const directory = this._settingsFile.get_parent();
            if (!directory.query_exists(null))
                directory.make_directory_with_parents(null);
            this._settingsFile.replace_contents(
                new TextEncoder().encode(next.join('\n') + '\n'),
                etag, false, Gio.FileCreateFlags.PRIVATE, null,
            );
            this._showSettings(next);
        } catch (error) {
            if (previous)
                this._showSettings(previous);
            Main.notifyError('DeX Ubuntu', `Não foi possível salvar as configurações: ${error.message}`);
        }
    }

    _openPhoneFiles() {
        try {
            Gio.Subprocess.new(
                ['/usr/bin/gjs', '-m', this.dir.get_child('open-phone-files.js').get_path()],
                Gio.SubprocessFlags.NONE,
            );
        } catch (error) {
            Main.notifyError('DeX Ubuntu', `Não foi possível abrir os arquivos do celular. ${error.message}`);
        }
    }

    _run(action) {
        const proc = Gio.Subprocess.new(
            ['/usr/bin/systemctl', '--user', action, SERVICE],
            Gio.SubprocessFlags.NONE,
        );
        proc.wait_async(null, (subprocess, result) => {
            try {
                subprocess.wait_finish(result);
                this._refresh();
            } catch (error) {
                console.error(`DeX Ubuntu: ${error.message}`);
            }
        });
    }

    _refresh() {
        const indicator = this._indicator;
        if (!indicator)
            return;
        const proc = Gio.Subprocess.new(
            ['/usr/bin/systemctl', '--user', 'is-active', SERVICE],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE,
        );
        proc.communicate_utf8_async(null, null, (subprocess, result) => {
            if (this._indicator !== indicator)
                return;
            try {
                const [, stdout] = subprocess.communicate_utf8_finish(result);
                const active = subprocess.get_successful() && stdout.trim() === 'active';
                this._status.label.text = active ? 'Pronto para conectar via USB' : 'Observador parado';
                this._icon.opacity = active ? 255 : 120;
                this._indicator.accessible_name = active ? 'DeX Ubuntu — pronto para conectar' : 'DeX Ubuntu — parado';
            } catch (error) {
                this._status.label.text = 'Não foi possível consultar o serviço';
                console.error(`DeX Ubuntu: ${error.message}`);
            }
        });
    }

    disable() {
        if (this._timer) {
            GLib.Source.remove(this._timer);
            this._timer = 0;
        }
        this._indicator?.destroy();
        this._indicator = null;
    }
}
