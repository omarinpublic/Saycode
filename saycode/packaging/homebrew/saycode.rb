# Homebrew formula for our own tap: brew install omarinpublic/saycode/saycode
# Fill it with packaging/fill.mjs, then it goes in the repository omarinpublic/homebrew-saycode as Formula/saycode.rb.
class Saycode < Formula
  desc "Coding agent for the terminal that checks its work before it says done"
  homepage "https://getsaywork.com/saycode"
  version "@VERSION@"
  # An official release is used under Saywork's terms; the engine's upstream parts are Apache-2.0 (LICENSING.md).
  license :cannot_represent

  on_macos do
    on_arm do
      url "@MACOS_ARM64_URL@"
      sha256 "@MACOS_ARM64_SHA@"
    end
    on_intel do
      url "@MACOS_X64_URL@"
      sha256 "@MACOS_X64_SHA@"
    end
  end
  on_linux do
    on_intel do
      url "@LINUX_X64_URL@"
      sha256 "@LINUX_X64_SHA@"
    end
  end

  depends_on "node"

  resource "companion" do
    url "@COMPANION_URL@"
    sha256 "@COMPANION_SHA@"
  end
  resource "config" do
    url "@CONFIG_URL@"
    sha256 "@CONFIG_SHA@"
  end
  resource "pro" do
    url "@PRO_URL@"
    sha256 "@PRO_SHA@"
  end
  resource "models" do
    url "@MODELS_URL@"
    sha256 "@MODELS_SHA@"
  end

  def install
    libexec.install "saycode"
    resource("companion").stage do
      system "npm", "install", *std_npm_args(prefix: false), "--prefix", libexec/"companion", "."
    end
    (libexec/"release").install resource("config"), resource("pro"), resource("models")
    # The settings are the person's, in their home folder, so they are written at the first start, not here.
    (bin/"saycode").write <<~SH
@WRAPPER@
    SH
    chmod 0755, bin/"saycode"
  end

  test do
    assert_match(/\d+\.\d+/, shell_output("#{libexec}/saycode --version"))
  end
end
