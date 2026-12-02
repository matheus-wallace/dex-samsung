import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

function notify(message) {
    const executable = GLib.find_program_in_path('notify-send');
    if (executable)
        Gio.Subprocess.new([executable, 'DeX Ubuntu', message], Gio.SubprocessFlags.NONE);
    else
        printerr(message);
}

const usbHelp = 'Desbloqueie o celular e selecione Transferência de arquivos nas opções USB. Toque em Permitir se o Android pedir acesso aos dados.';

try {
    const fileManager = Gio.AppInfo.get_default_for_type('inode/directory', true);
    if (!fileManager)
        throw new Error('Nenhum gerenciador de arquivos está configurado.');

    const phones = Gio.VolumeMonitor.get().get_volumes()
        .map(volume => volume.get_activation_root())
        .filter(root => root?.has_uri_scheme('mtp'));

    if (phones.length === 0) {
        notify(`Nenhum celular disponível. ${usbHelp}`);
    } else {
        const location = phones.length === 1 ? phones[0] : Gio.File.new_for_uri('computer:///');
        // The file manager mounts the location and handles system prompts.
        if (!fileManager.launch([location], null))
            throw new Error('O gerenciador de arquivos não abriu.');

        if (phones.length === 1) {
            try {
                const folders = location.enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
                try {
                    if (!folders.next_file(null))
                        notify(usbHelp);
                } finally {
                    folders.close(null);
                }
            } catch (error) {
                if (!error.matches(Gio.io_error_quark(), Gio.IOErrorEnum.NOT_MOUNTED))
                    throw error;
            }
        }
    }
} catch (error) {
    notify(`Não foi possível abrir os arquivos do celular. ${error.message}`);
}
