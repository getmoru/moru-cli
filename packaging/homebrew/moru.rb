class Moru < Formula
  desc "Zero-footprint Rust launcher for Claude Code, Codex CLI, Grok, and AGY with Moru Core"
  homepage "https://github.com/taehwandev/moru-cli"
  version "26.50.2"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/taehwandev/moru-cli/releases/download/v#{version}/moru-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_MACOS_ARM64_SHA256"
    else
      url "https://github.com/taehwandev/moru-cli/releases/download/v#{version}/moru-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_MACOS_X86_64_SHA256"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/taehwandev/moru-cli/releases/download/v#{version}/moru-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_LINUX_ARM64_SHA256"
    else
      url "https://github.com/taehwandev/moru-cli/releases/download/v#{version}/moru-x86_64-unknown-linux-gnu.tar.gz"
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
