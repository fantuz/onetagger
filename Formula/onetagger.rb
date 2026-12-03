class Onetagger < Formula
  desc "Music library tagging application and command-line tools"
  homepage "https://github.com/fantuz/onetagger"
  url "https://github.com/fantuz/onetagger.git", tag: "v2.6.4", revision: "2d430496287eab9273dd0c692828fc1628ced93e"
  license "GPL-3.0-only"
  revision 1

  depends_on "cmake" => :build
  depends_on "node@24" => :build
  depends_on "pnpm" => :build
  depends_on "rustup" => :build
  depends_on :macos

  def install
    ENV.prepend_path "PATH", Formula["node@24"].opt_bin
    ENV["RUSTUP_HOME"] = buildpath/"rustup"
    ENV["CARGO_HOME"] = buildpath/"cargo-home"
    rustup = Formula["rustup"].opt_bin/"rustup"
    toolchain = (buildpath/"rust-toolchain.toml").read[/^channel = "([^"]+)"/, 1]
    if (source_commit = stable.specs[:revision])
      ohai "Building OneTagger #{version} from #{source_commit}"
      ENV["GITHUB_SHA"] = source_commit
    end

    system "pnpm", "--dir", "client", "install", "--frozen-lockfile", "--store-dir", buildpath/"pnpm-store"
    system "pnpm", "--dir", "client", "run", "build"
    system rustup, "toolchain", "install", toolchain, "--profile", "minimal"
    system rustup, "run", toolchain, "cargo", "build", "--locked", "--release", "-p", "onetagger", "-p", "onetagger-cli"

    # Use the tap's packaging fixes even for older releases. Read the manifest,
    # icon and native executables from the exact source Homebrew built.
    arch = Hardware::CPU.arm? ? "arm64" : "x86_64"
    ENV["CARGO"] = Formula["rustup"].opt_bin/"cargo"
    system rustup, "run", toolchain, "/usr/bin/python3", "-B", tap.path/"ci/package_macos.py",
           "--source-root", buildpath, "--arch", arch
    libexec.install "target/release/bundle/osx/OneTagger.app"
    bin.install_symlink libexec/"OneTagger.app/Contents/MacOS/onetagger"
    bin.install "target/release/onetagger-cli"
  end

  def post_install
    # Homebrew finishes fixing Mach-O load commands before this hook runs.
    app = libexec.realpath/"OneTagger.app"
    system "/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", app
    system "/usr/bin/codesign", "--verify", "--deep", "--strict", app
  end

  def caveats
    <<~EOS
      To launch OneTagger from Finder, link the app into your Applications folder.
        mkdir -p "$HOME/Applications"
        ln -s "#{opt_libexec}/OneTagger.app" "$HOME/Applications/OneTagger.app"
      This link follows Homebrew upgrades. You can also run onetagger from Terminal.
    EOS
  end

  test do
    app = libexec/"OneTagger.app"
    system "/usr/bin/codesign", "--verify", "--deep", "--strict", app
    assert_equal (app/"Contents/MacOS/onetagger").realpath, (bin/"onetagger").realpath
    assert_equal "onetagger #{version}", shell_output("#{bin}/onetagger --version").strip
    assert_equal "onetagger-cli #{version}", shell_output("#{bin}/onetagger-cli --version").strip
    assert_equal 1, JSON.parse(shell_output("#{bin}/onetagger-cli lookup-providers --json")).fetch("schema")
  end
end
