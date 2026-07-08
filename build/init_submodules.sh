#!/bin/sh

set -e

CORES=`getconf _NPROCESSORS_ONLN`

if ! hash meson 2> /dev/null; then
  echo "Missing meson. Please install meson!"
  exit 1
fi

clean() {
  for mod in dpdk rdma-core spdk deps/pcm; do
    rm -rf "$mod/build/"
  done
}

if [ "$1" = "clean" ]; then
  clean
  exit 0
fi

echo building RDMA-CORE
cd rdma-core
if ! EXTRA_CMAKE_FLAGS="-DENABLE_STATIC=1 -DNO_PYVERBS=1 -DENABLE_RESOLVE_NEIGH=0" MAKEFLAGS=-j$CORES ./build.sh; then
  echo "Building rdma-core failed"
  echo "If you see \"Does not match the generator used previously\" try running \"make submodules-clean\" first"
  exit 1
fi
cd ..

echo building DPDK

disable_driver='crypto/*,raw/*,baseband/*,net/af_packet,net/af_xdp,net/ark,net/atlantic,net/avp,net/axgbe,net/bnx2x,net/bonding,net/cnxk,net/cxgbe,net/dpaa,net/dpaa2,net/e1000,net/ena,net/enetc,net/enetfec,net/enic,net/fm10k,net/hinic,net/hns3,net/iavf,net/ice,net/igc,net/ionic,net/ipn3ke,net/kni,net/liquidio,net/memif,net/mlx4,net/mvneta,net/mvpp2,net/nfb,net/nfp,net/ngbe,net/octeontx,net/octeontx_ep,net/pcap,net/pfe,net/qede,net/sfc,net/softnic,net/thunderx,net/txgbe,net/vhost,net/virtio,net/vmxnet3'

export EXTRA_CFLAGS=-I$PWD/rdma-core/build/include
export EXTRA_LDFLAGS=-L$PWD/rdma-core/build/lib
export PKG_CONFIG_PATH=$PWD/rdma-core/build/lib/pkgconfig

cd dpdk
meson build
meson configure -Ddisable_drivers=$disable_driver -Dexamples='' -Denable_kmods=false -Dtests=false build
meson configure -Dprefix=$PWD/build build
ninja -C build
ninja -C build install
cd ..

export EXTRA_CFLAGS=
export EXTRA_LDFLAGS=
export PKG_CONFIG_PATH=

echo building SPDK
cd spdk
./configure --with-dpdk=$PWD/../dpdk/build/ --without-fuse --without-nvme-cuse
make -j $CORES
cd ..

echo building PCM
cd deps/pcm
mkdir -p build
cd build
cmake ..
make PCM_STATIC -j $CORES
cd ../../../
