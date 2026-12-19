# TEMPLATE: Filled at release time with real SHA256 checksums before publishing to taehwandev/homebrew-tap.
# Release tags and the package version share the bare Moru CalVer form (e.g. 26.51.0); earlier v-prefixed tags stay as they are.
class Moru < Formula
  desc "Zero-footprint Rust launcher for Claude Code, Codex CLI, Antigravity (Google), and Grok Build"
  homepage "https://github.com/getmoru/moru-cli"
  version "26.50.3"
  license "FSL-1.1-Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/getmoru/moru-cli/releases/download/#{version}/moru-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_MACOS_ARM64_SHA256"
    else
      url "https://github.com/getmoru/moru-cli/releases/download/#{version}/moru-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_MACOS_X86_64_SHA256"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/getmoru/moru-cli/releases/download/#{version}/moru-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_LINUX_ARM64_SHA256"
    else
      url "https://github.com/getmoru/moru-cli/releases/download/#{version}/moru-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_LINUX_X86_64_SHA256"
    end
  end

  def install
    bin.install "moru"
  end

  test do
    assert_match "moru #{version}", shell_output("#{bin}/moru --version")
  end
end
