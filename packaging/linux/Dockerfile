# The BUILDER image for the Linux AppImage of QymCAD.
# The base is Ubuntu 22.04 (glibc 2.35) ON PURPOSE: the AppImage then starts on every distribution with
# glibc >= 2.35 (Ubuntu 22.04+, Debian 12+, Fedora 36+, a current Arch). Building on a newer distribution is
# not an option: glibc would come out newer than the one on a friend's 24.04 LTS and the binary would not
# start at all.
#
# The kernel is OUR FORK OF OCCT 8.0.1, built FROM SOURCE - the one the program is developed and tested against
# (QymIs-Tech/OCCT, tag V8_0_1-qymcad-1): apt on Ubuntu 22.04 carries only OCCT 7.5. Only the modelling modules (Draw and Visualization are off - the
# drawing here is our own, in egui/wgpu).
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential cmake git wget curl ca-certificates file patchelf zsync \
        librsvg2-bin desktop-file-utils \
        # dev headers for the GUI (egui/glow/winit) - the runtime .so files are gathered by linuxdeploy from ldd:
        libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxext-dev \
        libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libssl-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*

# --- the OCCT fork from source -> /opt/occt (only the modules that are needed) ---
# THE KERNEL IS OUR FORK OF OCCT 8.0.1, built so on purpose (packaging/README.md, "The kernel"):
# - QymIs-Tech/OCCT at the tag below (OCCT 8.0.1 with our patches): the bridge is written and tested against it;
# - exceptions on (BUILD_RELEASE_DISABLE_EXCEPTIONS off): the checks of OCCT that throw stay in, the bridge refuses on them;
# - signals converted (OCC_CONVERT_SIGNALS, the default of OCCT off MSVC): a fault inside OCCT comes back as a refusal.
ARG OCCT_TAG=V8_0_1-qymcad-1
# the commit of the fork the tag stands on: the cache of the layers is keyed by the text of this step, and the tag's
# name alone does not change when the tag moves to a new commit of the fork
ARG OCCT_COMMIT=eacb156ee9
RUN echo "OCCT ${OCCT_TAG} at ${OCCT_COMMIT}" \
    && wget -q "https://github.com/QymIs-Tech/OCCT/archive/refs/tags/${OCCT_TAG}.tar.gz" -O /tmp/occt.tar.gz \
    && tar xf /tmp/occt.tar.gz -C /tmp \
    && cmake -S /tmp/OCCT-* -B /tmp/occt-build \
        -DCMAKE_BUILD_TYPE=Release \
        -DBUILD_LIBRARY_TYPE=Shared \
        -DINSTALL_DIR=/opt/occt \
        -DBUILD_RELEASE_DISABLE_EXCEPTIONS=OFF \
        -DBUILD_MODULE_Draw=OFF \
        -DBUILD_MODULE_Visualization=OFF \
        -DBUILD_DOC_Overview=OFF \
        -DUSE_FREETYPE=OFF -DUSE_TK=OFF -DUSE_FREEIMAGE=OFF \
        -DUSE_RAPIDJSON=OFF -DUSE_DRACO=OFF -DUSE_OPENGL=OFF -DUSE_GLES2=OFF \
    && cmake --build /tmp/occt-build --target install -j"$(nproc)" \
    && rm -rf /tmp/occt* \
    && echo "/opt/occt/lib" > /etc/ld.so.conf.d/occt.conf && ldconfig

# --- Rust toolchain ---
#
# PINNED TO WHAT THE PACKAGE IS BUILT WITH BY HAND, not to the floor in the manifest. The two answer
# different questions: `rust-version` is the oldest compiler that can build this at all - a courtesy to
# whoever builds from source - while this line decides which compiler produces the file people download.
# Those must be the same compiler as a local `just pkg-linux`, or a difference shows up only in the
# package, where it is hardest to find.
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.96.0 --profile minimal
ENV PATH="/root/.cargo/bin:${PATH}"

# --- linuxdeploy + appimagetool (AppDir -> .AppImage; extract-and-run, so that FUSE is not needed in Docker) ---
RUN wget -q https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage -O /usr/local/bin/linuxdeploy \
    && wget -q https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage -O /usr/local/bin/appimagetool \
    && chmod +x /usr/local/bin/linuxdeploy /usr/local/bin/appimagetool
ENV APPIMAGE_EXTRACT_AND_RUN=1

# the OCCT paths for the build.rs of qymcad-occt, plus the runtime linking during the build
ENV OCCT_INCLUDE_DIR=/opt/occt/include/opencascade \
    OCCT_LIB_DIR=/opt/occt/lib \
    LD_LIBRARY_PATH=/opt/occt/lib

WORKDIR /src
