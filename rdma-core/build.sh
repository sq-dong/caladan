#!/bin/bash
set -e

SRCDIR=`dirname $0`
BUILDDIR="$SRCDIR/build"

mkdir -p "$BUILDDIR"

if hash cmake3 2>/dev/null; then
    # CentOS users are encouraged to install cmake3 from EPEL
    CMAKE=cmake3
else
    CMAKE=cmake
fi

if hash ninja-build 2>/dev/null; then
    # Fedora uses this name
    NINJA=ninja-build
elif hash ninja 2>/dev/null; then
    NINJA=ninja
fi

cd "$BUILDDIR"

# CMake 4.x removed compatibility with projects declaring cmake_minimum_required < 3.5
CMAKE_POLICY_MIN="-DCMAKE_POLICY_VERSION_MINIMUM=3.5"

if [ "x$NINJA" == "x" ]; then
    $CMAKE -DIN_PLACE=1 $CMAKE_POLICY_MIN ${EXTRA_CMAKE_FLAGS:-} ..
    make
else
    $CMAKE -DIN_PLACE=1 -GNinja $CMAKE_POLICY_MIN ${EXTRA_CMAKE_FLAGS:-} ..
    $NINJA
fi
