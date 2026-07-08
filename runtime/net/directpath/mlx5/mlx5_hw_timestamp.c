/*
 * mlx5_hw_timestamp.c - initialize MLX5 HCA core clock for directpath RX timestamps
 */

#ifdef DIRECTPATH

#include <base/log.h>

#include <infiniband/mlx5dv.h>

#include "mlx5_hw_timestamp.h"
#include "mlx5.h"

bool mlx5_hw_ts_enabled;
double mlx5_device_us_per_cycle;
uint32_t mlx5_curr_hw_time;
void *mlx5_hca_core_clock;

int mlx5_hw_timestamp_init(struct ibv_context *context,
                           uint32_t hca_core_clock_khz)
{
	struct mlx5dv_context mlx5_ctx = {0};
	int ret;

	mlx5_hw_ts_enabled = false;
	mlx5_hca_core_clock = NULL;

	if (!hca_core_clock_khz) {
		log_warn("mlx5: hca_core_clock unavailable, RX stats use poll-time rdtsc");
		return 0;
	}

	mlx5_device_us_per_cycle = 1000.0 / (double)hca_core_clock_khz;

	mlx5_ctx.comp_mask = MLX5DV_CONTEXT_MASK_HCA_CORE_CLOCK;
	ret = mlx5dv_query_device(context, &mlx5_ctx);
	if (ret || !(mlx5_ctx.comp_mask & MLX5DV_CONTEXT_MASK_HCA_CORE_CLOCK)) {
		log_warn("mlx5: could not map HCA core clock, RX stats use poll-time rdtsc");
		return 0;
	}

	mlx5_hca_core_clock = mlx5_ctx.hca_core_clock;
	mlx5_hw_ts_enabled = true;
	return 0;
}

#endif /* DIRECTPATH */
