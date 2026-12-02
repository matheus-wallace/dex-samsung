import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

const SERVICE = 'dex-ubuntu.service';

export default class DexUbuntuExtension extends Extension {
    enable() {
        this._indicator = new PanelMenu.Button(0.0, 'DeX Ubuntu');
        this._icon = new St.Icon({
            icon_name: 'phone-symbolic',
            style_class: 'system-status-icon',
        });
        this._indicator.add_child(this._icon);

        this._status = new PopupMenu.PopupMenuItem('Verificando serviço…', { reactive: false });
        this._indicator.menu.addMenuItem(this._status);
        this._indicator.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this._indicator.menu.addAction('Abrir / reconectar DeX', () => this._run('restart'));
        this._indicator.menu.addAction('Parar DeX', () => this._run('stop'));
        this._indicator.menu.addAction('Iniciar observador USB', () => this._run('start'));
        this._indicator.set_tooltip_text('DeX Ubuntu');
        this.addToStatusArea('dex-ubuntu', this._indicator);
        this._refresh();
        this._timer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 3, () => {
            this._refresh();
            return GLib.SOURCE_CONTINUE;
        });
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
        const proc = Gio.Subprocess.new(
            ['/usr/bin/systemctl', '--user', 'is-active', SERVICE],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE,
        );
        proc.communicate_utf8_async(null, null, (subprocess, result) => {
            try {
                const [, stdout] = subprocess.communicate_utf8_finish(result);
                const active = subprocess.get_successful() && stdout.trim() === 'active';
                this._status.label.text = active ? 'Pronto para conectar via USB' : 'Observador parado';
                this._icon.icon_name = active ? 'phone-symbolic' : 'phone-hangup-symbolic';
                this._indicator.set_tooltip_text(active ? 'DeX Ubuntu — pronto para conectar' : 'DeX Ubuntu — parado');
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
