// Uninstall.exe, which the installer puts next to the dashboard.
// It removes the dashboard and the desktop icons that open it. Installed programs may hold
// saves, so they stay unless asked for, and then go to the Recycle Bin.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.VisualBasic.FileIO;

static class Uninstall
{
    public const string FileName = "Uninstall.exe";
    const string Programs = "Slop Jamz"; // FOLDER in src/install.rs

    /// <summary>A running exe can't be deleted, so the work is done by a copy in the temp folder. The next uninstall reuses it.</summary>
    public static void RunFromTemp()
    {
        string copy = Path.Combine(Path.GetTempPath(), "Slop-Jamz-Uninstall.exe");
        try { File.WriteAllBytes(copy, File.ReadAllBytes(Application.ExecutablePath)); }
        catch (IOException) { throw new SetupException("The uninstaller is already open."); }
        Process.Start(new ProcessStartInfo(copy, "--uninstall \"" + Path.GetDirectoryName(Application.ExecutablePath) + "\"")
            { WorkingDirectory = Path.GetTempPath(), UseShellExecute = true });
    }

    /// <summary>The installer starts this when it is done. It may still be closing, so this keeps trying for a while.</summary>
    public static void RemoveInstaller(string setup)
    {
        // Nothing but our installer, whatever its file is called now.
        if (!File.Exists(setup) || FileVersionInfo.GetVersionInfo(setup).FileDescription != Setup.Title) return;
        for (int i = 0; i < 60 && File.Exists(setup); i++)
            try { File.Delete(setup); }
            catch (Exception) { Thread.Sleep(500); }
    }

    public static string[] Installed(string folder)
    {
        string p = Path.Combine(folder, Programs);
        return Directory.Exists(p) ? Directory.GetDirectories(p).Select(Path.GetFileName).Where(n => !n.StartsWith(".")).ToArray() : new string[0];
    }

    /// <summary>Removes the dashboard and returns what to tell the user.</summary>
    public static string Run(string folder, bool programsToo)
    {
        string exe = Path.Combine(folder, Setup.ExeName), self = Path.Combine(folder, FileName), programs = Path.Combine(folder, Programs);
        if (!File.Exists(self)) throw new SetupException("There is no dashboard to remove in that folder.");

        // Before anything is deleted, so it is all or nothing.
        string busy = Running(programsToo ? folder + "\\" : exe);
        if (busy != null) throw new SetupException("Close " + busy + " first, then try again.");

        if (programsToo && Directory.Exists(programs))
        {
            FileSystem.DeleteDirectory(programs, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin);
            if (Directory.Exists(programs)) throw new SetupException("Some programs couldn't be removed. Close them and try again.");
        }
        else if (Directory.Exists(programs) && Installed(folder).Length == 0)
        {
            foreach (string f in new[] { ".catalog.json", ".settings.json" }) File.Delete(Path.Combine(programs, f));
            RemoveIfEmpty(programs);
        }
        foreach (string f in new[] { exe, exe + ".old", exe + ".new" }) File.Delete(f);
        RemoveIcons(exe);
        for (int i = 0; ; i++) // the copy that started this one may still be closing
            try { File.Delete(self); break; }
            catch (UnauthorizedAccessException) { if (i == 20) throw; Thread.Sleep(250); }

        if (RemoveIfEmpty(folder)) return "The dashboard has been removed.";
        return "The dashboard has been removed. " + (Installed(folder).Length > 0 ? "Your programs are still in:\n" : "Files that aren't part of it are still in:\n") + folder;
    }

    static bool RemoveIfEmpty(string folder)
    {
        if (!Directory.EnumerateFileSystemEntries(folder).Any()) try { Directory.Delete(folder); } catch (IOException) { }
        return !Directory.Exists(folder);
    }

    /// <summary>The name of a running program whose path starts with `path`, or null.</summary>
    static string Running(string path)
    {
        foreach (var p in Process.GetProcesses())
            using (p)
                try
                {
                    string file = p.MainModule.FileName;
                    if (file.StartsWith(path, StringComparison.OrdinalIgnoreCase))
                        return Path.GetFileName(file).Equals(Setup.ExeName, StringComparison.OrdinalIgnoreCase) ? "the dashboard" : Path.GetFileName(file);
                }
                catch (Exception) { } // system processes can't be asked
        return null;
    }

    /// <summary>Only icons that open this dashboard, whatever they are called now; one for another copy stays.</summary>
    static void RemoveIcons(string exe)
    {
        foreach (string file in Directory.GetFiles(Setup.Desktop, "*.lnk"))
            try
            {
                var link = (IShellLinkW)new ShellLink();
                ((IPersistFile)link).Load(file, 0);
                var target = new StringBuilder(1024);
                link.GetPath(target, target.Capacity, IntPtr.Zero, 0);
                if (target.ToString().Equals(exe, StringComparison.OrdinalIgnoreCase)) File.Delete(file);
            }
            catch (Exception) { } // not a readable shortcut, so not ours
    }
}

class UninstallForm : Form
{
    readonly CheckBox programs = new CheckBox();
    readonly Label status = new Label();
    readonly Button remove = new Button(), close = new Button();

    public UninstallForm(string folder)
    {
        SuspendLayout();
        SetupForm.Dress(this, "Slop Jamz Dashboard Uninstall", new Size(540, 280), "Removes the dashboard and its desktop icon.");
        var where = new Label { Text = "It will be removed from:\n" + folder, ForeColor = SetupForm.Soft, Bounds = new Rectangle(22, 100, 494, 42), AutoEllipsis = true, UseMnemonic = false };
        int n = Uninstall.Installed(folder).Length;
        programs.Text = "Also remove the programs it installed (" + n + "), including their saves.\nThey go to the Recycle Bin.";
        programs.Bounds = new Rectangle(25, 146, 490, 46); programs.CheckAlign = programs.TextAlign = ContentAlignment.TopLeft;
        programs.Visible = n > 0; programs.TabIndex = 0;
        status.Bounds = new Rectangle(22, 200, 270, 74); status.UseMnemonic = false; status.AutoEllipsis = true;
        SetupForm.Style(close, "&Cancel", new Rectangle(296, 224, 100, 36), SetupForm.Panel, Color.White); close.TabIndex = 2;
        SetupForm.Style(remove, "&Uninstall", new Rectangle(406, 224, 110, 36), SetupForm.Gold, Color.Black); remove.TabIndex = 1;
        close.Click += delegate { Close(); };
        CancelButton = close;
        remove.Click += delegate
        {
            bool all = programs.Checked;
            programs.Enabled = remove.Enabled = close.Enabled = false;
            status.ForeColor = Color.White; status.Text = "Removing...";
            var t = new Thread(() =>
            {
                string text; bool ok = true;
                try { text = Uninstall.Run(folder, all); }
                catch (Exception e) { text = Setup.Explain(e); ok = false; }
                BeginInvoke((Action)(() => Finish(text, ok)));
            });
            t.SetApartmentState(ApartmentState.STA); // for reading the shortcuts
            t.Start();
        };
        Controls.AddRange(new Control[] { where, programs, status, close, remove });
        ResumeLayout(false); PerformLayout();
    }

    void Finish(string text, bool ok)
    {
        status.Text = text; close.Enabled = true;
        if (!ok) { status.ForeColor = SetupForm.Bad; programs.Enabled = remove.Enabled = true; return; }
        programs.Visible = remove.Visible = false;
        close.Text = "&Close"; close.Left = remove.Left; close.Width = remove.Width;
        status.Width = close.Left - status.Left - 12;
        close.Focus();
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (!close.Enabled && e.CloseReason != CloseReason.WindowsShutDown) e.Cancel = true; // not halfway
        base.OnFormClosing(e);
    }
}
