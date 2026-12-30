// Installer for the Slop Jamz dashboard: asks for a place, makes a "Slop Jamz Dashboard"
// folder there, downloads the newest release into it, adds a desktop icon, and opens it.
// The dashboard then deletes the installer.
// Built by build.ps1 with the compiler in Windows, so this is C# 5.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Net;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

[assembly: AssemblyTitle("Slop Jamz Dashboard Setup")]
[assembly: AssemblyProduct("Slop Jamz Dashboard")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.7.2")]

static class Program
{
    [STAThread]
    static void Main(string[] args)
    {
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        try
        {
            if (args.Length == 2 && args[0] == "--uninstall") Application.Run(new UninstallForm(args[1]));
            else if (Path.GetFileName(Application.ExecutablePath).Equals(Uninstall.FileName, StringComparison.OrdinalIgnoreCase)) Uninstall.RunFromTemp();
            else Application.Run(new SetupForm());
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
    const long MaxSize = 300L << 20;

    /// <summary>SLOPJAMZ_UPDATE_URL points a test at another server, as in the dashboard.</summary>
    static string Releases
    {
        get { return Environment.GetEnvironmentVariable("SLOPJAMZ_UPDATE_URL") ?? "https://github.com/Slop-Jamz/slop-jamz-dashboard/releases"; }
    }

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

    /// <summary>Downloads the newest release into `folder` and returns the path of the exe.</summary>
    public static string Install(string folder, Action<string, int> progress, Func<bool> cancelled)
    {
        string exe = Path.Combine(folder, ExeName), fresh = exe + ".new";
        bool made = !Directory.Exists(folder), done = false;
        try
        {
            // First, so a folder we can't use is reported before the download.
            try { Directory.CreateDirectory(folder); using (File.Create(fresh)) { } }
            catch (UnauthorizedAccessException) { throw new SetupException("Windows doesn't allow saving there. Choose another location, such as your Documents folder."); }

            progress("Looking for the newest version...", 0);
            string version, sha; long size;
            Newest(out version, out sha, out size);
            string label = "Downloading version " + version + "...";
            progress(label, 0);
            string got = Download(Releases + "/download/v" + version + "/" + ExeName, fresh, size, p => progress(label, p), cancelled);
            if (!got.Equals(sha, StringComparison.OrdinalIgnoreCase)) throw new SetupException("The download was damaged. Please try again.");
            Swap(exe, fresh);
            CopySelf(Path.Combine(folder, Uninstall.FileName));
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

    /// <summary>This exe is also the uninstaller (Uninstaller.cs).</summary>
    public static void CopySelf(string to) { File.WriteAllBytes(to, File.ReadAllBytes(Application.ExecutablePath)); }

    static HttpWebResponse Get(string url)
    {
        var r = (HttpWebRequest)WebRequest.Create(url);
        r.UserAgent = "slop-jamz-installer";
        r.Timeout = r.ReadWriteTimeout = 30000;
        return (HttpWebResponse)r.GetResponse();
    }

    /// <summary>Every release has an update.json with its version, size and hash.</summary>
    static void Newest(out string version, out string sha, out long size)
    {
        string text;
        using (var r = Get(Releases + "/latest/download/update.json"))
        using (var s = new StreamReader(r.GetResponseStream(), Encoding.UTF8)) text = s.ReadToEnd();
        try
        {
            var d = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(text);
            version = (string)d["version"]; sha = (string)d["sha256"]; size = Convert.ToInt64(d["size"]);
        }
        catch (Exception) { throw new SetupException("The release information couldn't be read. Please try again later."); }
        if (!Regex.IsMatch(version, @"^\d+\.\d+\.\d+$") || sha.Length != 64 || size <= 0 || size > MaxSize)
            throw new SetupException("The release information couldn't be read. Please try again later.");
    }

    static string Download(string url, string to, long size, Action<int> progress, Func<bool> cancelled)
    {
        using (var sha = SHA256.Create())
        using (var r = Get(url))
        using (var from = r.GetResponseStream())
        using (var file = File.Create(to))
        {
            var buf = new byte[65536];
            long total = 0; int n, last = -1;
            while ((n = from.Read(buf, 0, buf.Length)) > 0)
            {
                if (cancelled()) throw new OperationCanceledException();
                total += n;
                if (total > size) break; // wrong file: the hash check reports it
                file.Write(buf, 0, n);
                sha.TransformBlock(buf, 0, n, null, 0);
                int p = (int)(total * 100 / size);
                if (p != last) progress(last = p);
            }
            sha.TransformFinalBlock(buf, 0, 0);
            return BitConverter.ToString(sha.Hash).Replace("-", "");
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

    /// <summary>
    /// Opens the dashboard and tells it where this installer is. A running exe can't delete itself,
    /// so the dashboard deletes it once it has closed (remove_installer in src/update.rs).
    /// </summary>
    public static void Open(string exe)
    {
        Process.Start(new ProcessStartInfo(exe, "--remove-installer \"" + Application.ExecutablePath + "\"")
            { WorkingDirectory = Path.GetDirectoryName(exe), UseShellExecute = true });
    }

    public static string Explain(Exception e)
    {
        var w = e as WebException;
        if (w != null)
        {
            var r = w.Response as HttpWebResponse;
            return r != null ? "GitHub answered with an error (" + (int)r.StatusCode + "). Please try again later."
                             : "Couldn't reach GitHub. Check your internet connection and try again.";
        }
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
        Dress(this, "Slop Jamz Dashboard Setup", new Size(540, 336), "Installs the newest version from GitHub.");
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
        Close();
    }

    void Tell(string m) { MessageBox.Show(this, m, Text, MessageBoxButtons.OK, MessageBoxIcon.Warning); }

    /// <summary>Closing during the download stops it and cleans up first.</summary>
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
