// Installer for the Slop Jamz dashboard: asks for a place, makes a "Slop Jamz Dashboard"
// folder there, puts the dashboard it carries into it, adds a desktop icon and opens it.
// The dashboard updates itself from then on. Nothing is downloaded here.
// With UNINSTALL defined the same files make Uninstall.exe (see Uninstaller.cs).
// Built by build.ps1 with the compiler in Windows, so this is C# 5.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;

#if UNINSTALL
[assembly: AssemblyTitle("Slop Jamz Dashboard Uninstall")]
#else
[assembly: AssemblyTitle(Setup.Title)]
#endif
[assembly: AssemblyProduct("Slop Jamz Dashboard")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.7.2")]

static class Program
{
    [STAThread]
    static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        try
        {
#if UNINSTALL
            if (args.Length == 2 && args[0] == "--uninstall") Application.Run(new UninstallForm(args[1]));
            else if (args.Length == 2 && args[0] == "--remove-installer") Uninstall.RemoveInstaller(args[1]);
            else Uninstall.RunFromTemp();
#else
            Application.Run(new SetupForm());
#endif
        }
        catch (Exception e) { MessageBox.Show(Setup.Explain(e), Setup.FolderName, MessageBoxButtons.OK, MessageBoxIcon.Warning); }
    }
}

/// <summary>A problem with a message meant for the user.</summary>
class SetupException : Exception { public SetupException(string m) : base(m) { } }

static class Setup
{
    public const string FolderName = "Slop Jamz Dashboard";
    public const string ExeName = "Slop-Jamz.exe";
    public const string Title = "Slop Jamz Dashboard Setup";

    /// <summary>The dashboard inside; build.ps1 gives this exe the same version.</summary>
    public static Version Version { get { return Assembly.GetExecutingAssembly().GetName().Version; } }

    /// <summary>The folder that will be made. Picking an existing "Slop Jamz Dashboard" folder does not nest another in it.</summary>
    public static string Target(string place)
    {
        place = place.Trim().Trim('"');
        if (!Regex.IsMatch(place, @"^([A-Za-z]:[\\/]|\\\\)")) throw new SetupException("Choose a full location, such as C:\\Games.");
        string full;
        try { full = Path.GetFullPath(place); }
        catch (Exception) { throw new SetupException("That location isn't a valid folder name."); }
        string trimmed = full.TrimEnd('\\');
        return Path.GetFileName(trimmed).Equals(FolderName, StringComparison.OrdinalIgnoreCase) ? trimmed : Path.Combine(full, FolderName);
    }

    /// <summary>Puts the dashboard into `folder` and returns the path of the exe.</summary>
    public static string Install(string folder, Action<string, int> progress, Func<bool> cancelled)
    {
        string exe = Path.Combine(folder, ExeName), fresh = exe + ".new";
        bool made = !Directory.Exists(folder), done = false;
        try
        {
            // First, so a folder we can't use is reported before anything else.
            try { Directory.CreateDirectory(folder); using (File.Create(fresh)) { } }
            catch (UnauthorizedAccessException) { throw new SetupException("Windows doesn't allow saving there. Choose another location, such as your Documents folder."); }

            Unpack("dashboard", fresh, p => progress("Installing...", p), cancelled);
            if (IsNewer(exe)) File.Delete(fresh); // it has updated itself since; don't take that back
            else Swap(exe, fresh);
            Unpack("uninstaller", Path.Combine(folder, Uninstall.FileName), p => { }, () => false);
            done = true;
            return exe;
        }
        finally
        {
            if (!done)
            {
                try { File.Delete(fresh); } catch (Exception) { }
                if (made) try { Directory.Delete(folder); } catch (Exception) { } // only works if empty
            }
        }
    }

    static bool IsNewer(string exe)
    {
        if (!File.Exists(exe)) return false;
        var v = FileVersionInfo.GetVersionInfo(exe);
        return new Version(v.FileMajorPart, v.FileMinorPart, v.FileBuildPart, 0) > Version;
    }

    /// <summary>Writes a file that build.ps1 put inside this exe.</summary>
    static void Unpack(string name, string to, Action<int> progress, Func<bool> cancelled)
    {
        using (var from = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using (var file = File.Create(to))
        {
            var buf = new byte[1 << 20];
            int n;
            while ((n = from.Read(buf, 0, buf.Length)) > 0)
            {
                if (cancelled()) throw new OperationCanceledException();
                file.Write(buf, 0, n);
                progress((int)(from.Position * 100 / from.Length));
            }
        }
    }

    /// <summary>A running exe can be renamed but not overwritten. The dashboard deletes the .old file when it starts.</summary>
    static void Swap(string exe, string fresh)
    {
        string old = exe + ".old";
        bool had = File.Exists(exe);
        try
        {
            File.Delete(old);
            if (had) File.Move(exe, old);
        }
        catch (Exception) { throw new SetupException("The dashboard in that folder is in use. Close it and try again."); }
        try { File.Move(fresh, exe); }
        catch (Exception) { if (had) File.Move(old, exe); throw; }
        try { File.Delete(old); } catch (Exception) { }
    }

    /// <summary>SLOPJAMZ_DESKTOP lets tests leave the real desktop alone.</summary>
    public static string Desktop
    {
        get { return Environment.GetEnvironmentVariable("SLOPJAMZ_DESKTOP") ?? Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory); }
    }

    public static void DesktopIcon(string exe)
    {
        var link = (IShellLinkW)new ShellLink();
        link.SetPath(exe);
        link.SetWorkingDirectory(Path.GetDirectoryName(exe));
        link.SetIconLocation(exe, 0);
        link.SetDescription("Install, open and update everything from Slop Jamz");
        ((IPersistFile)link).Save(Path.Combine(Desktop, FolderName + ".lnk"), true);
    }

    public static void Open(string exe)
    {
        Process.Start(new ProcessStartInfo(exe) { WorkingDirectory = Path.GetDirectoryName(exe), UseShellExecute = true });
    }

    /// <summary>A running exe can't delete itself, so Uninstall.exe deletes this one once it has closed.</summary>
    public static void RemoveInstaller(string folder)
    {
        try
        {
            Process.Start(new ProcessStartInfo(Path.Combine(folder, Uninstall.FileName), "--remove-installer \"" + Application.ExecutablePath + "\"")
                { WorkingDirectory = Path.GetTempPath(), UseShellExecute = true });
        }
        catch (Exception) { } // the install worked; a leftover file is no reason for an error
    }

    public static string Explain(Exception e)
    {
        return e is SetupException ? e.Message : "That didn't work: " + e.Message;
    }
}

class SetupForm : Form
{
    public static readonly Color Back = Color.FromArgb(12, 12, 12), Panel = Color.FromArgb(32, 32, 32),
        Gold = Color.FromArgb(245, 200, 30), Soft = Color.FromArgb(185, 185, 185), Bad = Color.FromArgb(255, 130, 110);

    readonly TextBox place = new TextBox();
    readonly Button browse = new Button(), install = new Button();
    readonly CheckBox icon = new CheckBox();
    readonly Label result = new Label(), status = new Label();
    readonly ProgressBar bar = new ProgressBar();
    volatile bool cancel;
    bool busy;

    public SetupForm()
    {
        SuspendLayout();
        Dress(this, "Slop Jamz Dashboard Setup", new Size(540, 336), "Installs version " + Setup.Version.ToString(3) + ". It updates itself after that.");
        var ask = new Label { Text = "&Where do you want the folder?", Bounds = new Rectangle(22, 104, 490, 22), TabIndex = 0 };

        place.Bounds = new Rectangle(24, 130, 390, 26);
        place.BackColor = Panel; place.ForeColor = Color.White; place.BorderStyle = BorderStyle.FixedSingle;
        place.AccessibleName = "Location"; place.TabIndex = 1;
        place.Text = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        place.TextChanged += delegate { ShowTarget(); };
        Style(browse, "&Browse...", new Rectangle(424, 129, 92, 28), Panel, Color.White); browse.TabIndex = 2;
        browse.Click += delegate { string p = FolderPicker.Pick(Handle, place.Text); if (p != null) place.Text = p; };

        result.Bounds = new Rectangle(22, 162, 494, 40); result.ForeColor = Soft; result.AutoEllipsis = true; result.UseMnemonic = false;
        icon.Text = "Create a &desktop icon"; icon.Checked = true; icon.Bounds = new Rectangle(25, 206, 300, 26); icon.TabIndex = 3;

        bar.Bounds = new Rectangle(24, 242, 492, 8); bar.Visible = false;
        status.Bounds = new Rectangle(22, 256, 340, 66); status.UseMnemonic = false;
        Style(install, "&Install", new Rectangle(386, 280, 130, 36), Gold, Color.Black); install.TabIndex = 4;
        install.Font = new Font("Segoe UI Semibold", 11f);
        install.Click += delegate { Start(); };
        AcceptButton = install;

        Controls.AddRange(new Control[] { ask, place, browse, result, icon, bar, status, install });
        ResumeLayout(false); PerformLayout();
        ShowTarget();
    }

    /// <summary>What the installer and uninstaller windows share.</summary>
    public static void Dress(Form f, string title, Size size, string sub)
    {
        f.AutoScaleDimensions = new SizeF(96, 96);
        f.AutoScaleMode = AutoScaleMode.Dpi;
        f.Text = title;
        f.Font = new Font("Segoe UI", 10f);
        f.BackColor = Back; f.ForeColor = Color.White;
        f.FormBorderStyle = FormBorderStyle.FixedSingle; f.MaximizeBox = false;
        f.StartPosition = FormStartPosition.CenterScreen;
        f.ClientSize = size;
        f.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        f.Controls.Add(new PictureBox { Bounds = new Rectangle(24, 20, 64, 64), SizeMode = PictureBoxSizeMode.Zoom,
            Image = Image.FromStream(Assembly.GetExecutingAssembly().GetManifestResourceStream("icon.png")) });
        f.Controls.Add(new Label { Text = "Slop Jamz Dashboard", Font = new Font("Segoe UI Semibold", 18f), ForeColor = Gold, Bounds = new Rectangle(100, 18, 420, 38) });
        f.Controls.Add(new Label { Text = sub, ForeColor = Soft, Bounds = new Rectangle(103, 56, 420, 24) });
    }

    public static void Style(Button b, string text, Rectangle r, Color back, Color fore)
    {
        b.Text = text; b.Bounds = r; b.BackColor = back; b.ForeColor = fore;
        b.FlatStyle = FlatStyle.Flat; b.FlatAppearance.BorderColor = Gold;
    }

    void ShowTarget()
    {
        status.Text = "";
        try { result.Text = "The dashboard goes in:\n" + Setup.Target(place.Text); install.Enabled = true; }
        catch (SetupException e) { result.Text = e.Message; install.Enabled = false; }
    }

    void Busy(bool on)
    {
        busy = on;
        place.Enabled = browse.Enabled = icon.Enabled = install.Enabled = !on;
        bar.Visible = on; bar.Value = 0;
    }

    void Start()
    {
        string folder = Setup.Target(place.Text);
        Busy(true);
        status.ForeColor = Color.White;
        new Thread(() =>
        {
            string exe = null; Exception error = null;
            try { exe = Setup.Install(folder, (t, p) => Ui(() => { status.Text = t; bar.Value = p; }), () => cancel); }
            catch (Exception e) { error = e; }
            Ui(() => Finish(exe, error));
        }) { IsBackground = true }.Start();
    }

    void Ui(Action a) { try { BeginInvoke(a); } catch (InvalidOperationException) { } }

    void Finish(string exe, Exception error)
    {
        Busy(false);
        if (cancel) { if (exe == null) { Close(); return; } }
        if (error != null) { status.ForeColor = Bad; status.Text = Setup.Explain(error); return; }

        if (icon.Checked)
            try { Setup.DesktopIcon(exe); }
            catch (Exception e) { Tell("The dashboard is installed, but the desktop icon couldn't be made: " + e.Message); }
        if (!cancel)
            try { Setup.Open(exe); }
            catch (Exception e) { Tell("The dashboard is installed in " + Path.GetDirectoryName(exe) + ", but it didn't open: " + e.Message); }
        Setup.RemoveInstaller(Path.GetDirectoryName(exe));
        Close();
    }

    void Tell(string m) { MessageBox.Show(this, m, Text, MessageBoxButtons.OK, MessageBoxIcon.Warning); }

    /// <summary>Closing while it works stops it and cleans up first.</summary>
    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (busy && e.CloseReason != CloseReason.WindowsShutDown) { cancel = true; e.Cancel = true; status.Text = "Stopping..."; }
        base.OnFormClosing(e);
    }
}

/// <summary>The modern Windows folder window; the one in WinForms is the old tree.</summary>
static class FolderPicker
{
    public static string Pick(IntPtr owner, string start)
    {
        var d = (IFileOpenDialog)new FileOpenDialog();
        d.SetOptions(0x20 | 0x40 | 0x800); // pick folders, real folders only, must exist
        d.SetTitle("Where should the \"" + Setup.FolderName + "\" folder go?");
        Guid id = typeof(IShellItem).GUID; IShellItem item;
        if (Directory.Exists(start) && SHCreateItemFromParsingName(start, IntPtr.Zero, ref id, out item) == 0) d.SetFolder(item);
        if (d.Show(owner) != 0) return null;
        d.GetResult(out item);
        string path; item.GetDisplayName(0x80058000, out path);
        return path;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    static extern int SHCreateItemFromParsingName(string path, IntPtr ctx, ref Guid id, out IShellItem item);
}

[ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")] class FileOpenDialog { }
[ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLink { }

// Only the methods used are spelled out; the rest keep the order right.
[ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFileOpenDialog
{
    [PreserveSig] int Show(IntPtr owner);
    void SetFileTypes(); void SetFileTypeIndex(); void GetFileTypeIndex(); void Advise(); void Unadvise();
    void SetOptions(uint o);
    void GetOptions(out uint o);
    void SetDefaultFolder(IShellItem i);
    void SetFolder(IShellItem i);
    void GetFolder(out IShellItem i);
    void GetCurrentSelection(out IShellItem i);
    void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string n);
    void GetFileName();
    void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string t);
    void SetOkButtonLabel(); void SetFileNameLabel();
    void GetResult(out IShellItem i);
}

[ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItem
{
    void BindToHandler(); void GetParent();
    void GetDisplayName(uint kind, [MarshalAs(UnmanagedType.LPWStr)] out string name);
}

[ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellLinkW
{
    void GetPath([MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int size, IntPtr data, uint flags); void GetIDList(); void SetIDList(); void GetDescription();
    void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string s);
    void GetWorkingDirectory();
    void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string s);
    void GetArguments(); void SetArguments(); void GetHotkey(); void SetHotkey(); void GetShowCmd(); void SetShowCmd(); void GetIconLocation();
    void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string s, int index);
    void SetRelativePath(); void Resolve();
    void SetPath([MarshalAs(UnmanagedType.LPWStr)] string s);
}
