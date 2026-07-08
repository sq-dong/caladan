/*
 * mlx5_hw_timestamp.h - MLX5 HCA core clock for RX ingress timing (directpath)
 */

#pragma once

#include <infiniband/mlx5dv.h>
#include <util/mmio.h>

#include <base/stddef.h>

#include "../defs.h"

struct mlx5_cqe64;

extern bool mlx5_hw_ts_enabled;
extern double mlx5_device_us_per_cycle;
extern uint32_t mlx5_curr_hw_time;
extern void *mlx5_hca_core_clock;

int mlx5_hw_timestamp_init(struct ibv_context *context,
                           uint32_t hca_core_clock_khz);

static inline void mlx5_hw_timestamp_update(void)
{
	if (!mlx5_hw_ts_enabled)
		return;

	mlx5_curr_hw_time = be32toh(mmio_read32_be(mlx5_hca_core_clock + 4));
}

static inline uint64_t mlx5_hw_timestamp_delay_us(struct mlx5_cqe64 *cqe)
{
	double us;
	uint32_t hwstamp = (uint32_t)be64toh(ACCESS_ONCE(cqe->timestamp));

	if (!mlx5_hw_ts_enabled)
		return 0;

	if (wraps_lte(hwstamp, mlx5_curr_hw_time)) {
		us = (double)(mlx5_curr_hw_time - hwstamp) * mlx5_device_us_per_cycle;
		return (uint64_t)us;
	}
	return 0;
}

/**
 * Estimated CPU TSC at NIC RX (HCA internal timer), or rdtsc() if unavailable.
 */
static inline uint64_t mlx5_cqe_ingress_tsc(struct mlx5_cqe64 *cqe)
{
	uint64_t delay_us;
	uint64_t now_tsc;

	if (!mlx5_hw_ts_enabled)
		return rdtsc();

	mlx5_hw_timestamp_update();
	delay_us = mlx5_hw_timestamp_delay_us(cqe);
	now_tsc = rdtsc();
	if (delay_us == 0)
		return now_tsc;
	return now_tsc - delay_us * cycles_per_us;
}
