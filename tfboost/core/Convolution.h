/*----------------------------------------------------------------------------
 *
 *   Copyright (C) 2020 Davide Brundu, Gian Matteo Cossu
 *
 *   This file is part of TFBoost Library.
 *
 *   TFBoost is free software: you can redistribute it and/or modify
 *   it under the terms of the GNU General Public License as published by
 *   the Free Software Foundation, either version 3 of the License, or
 *   (at your option) any later version.
 *
 *   TFBoost is distributed in the hope that it will be useful,
 *   but WITHOUT ANY WARRANTY; without even the implied warranty of
 *   MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 *   GNU General Public License for more details.
 *
 *   You should have received a copy of the GNU General Public License
 *   along with TFBoost.  If not, see <http://www.gnu.org/licenses/>.
 *
 *---------------------------------------------------------------------------*/
/*
 *  Convolution.h
 *
 *  Core signal-processing primitive: FFT-based (de)convolution.
 *  Free functions in namespace tfboost::core, called by the transform modules.
 *
 *  Created on: 01/06/2020
 *      Author: Davide Brundu
 */


#ifndef TFBOOST_CORE_CONVOLUTION_H_
#define TFBOOST_CORE_CONVOLUTION_H_


#include <cmath>
#include <tuple>
#include <limits>
#include <stdexcept>
#include <assert.h>
#include <utility>
#include <ratio>


#include <hydra/detail/Config.h>
#include <hydra/detail/BackendPolicy.h>
#include <hydra/Types.h>
#include <hydra/Function.h>
#include <hydra/Pdf.h>
#include <hydra/Integrator.h>
#include <hydra/Tuple.h>
#include <hydra/functions/Utils.h>
#include <hydra/functions/Math.h>

#include <hydra/Convolution.h>
#include <hydra/functions/ConvolutionFunctor.h>

#include <tfboost/Utils.h>
#include <tfboost/core/Spline.h>
#include <tfboost/detail/external/hydra/DeConvolution.h>
#include <tfboost/detail/external/hydra/functions/DeConvolutionFunctor.h>


namespace tfboost {

namespace core {

/*
 *  Convolve `signal` with `kernel` over [min, max] sampled on N points
 *  (FFT-based) and write the result into `data`.
 */
template<typename FFT_BACKEND, typename KERNEL, typename SIGNAL, typename DATA>
inline void convolve(FFT_BACKEND fft_backend,
                     KERNEL const& kernel,
                     SIGNAL const& signal,
                     DATA& data,
                     double const& min,
                     double const& max,
                     size_t const& N)
{
        SAFE_EXIT( data.size() != N, "In tfboost::core::convolve(): wrong size of data container.")

        // hydra::convolute() writes one value more than the size of its output, so
        // hydra::make_convolution(), whose buffer has just N, corrupts the memory
        // after it. It also rounds N up to a power of two while keeping [min, max],
        // which changes the time step of the result. Hence the call to convolute()
        // itself, with exactly N points and a buffer that has room for the extra one.
        typename FFT_BACKEND::device_backend_type fft_system;

        auto buffer = hydra_thrust::get_temporary_buffer<double>(fft_system, N+1);
        SAFE_EXIT( size_t(buffer.second) < N+1, "In tfboost::core::convolve(): not enough memory.")

        auto conv_data = hydra::make_range(buffer.first, buffer.first+N);

        hydra::convolute(fft_system, fft_backend, signal, kernel, min, max, conv_data, /*power_up*/false);

        hydra::copy(conv_data, data);

        hydra_thrust::return_temporary_buffer(fft_system, buffer.first, buffer.second);
}


/*
 *  Deconvolve `conv` by `signal` over [min, max] sampled on N points
 *  (FFT-based) and write the result into `data`.
 */
template<typename FFT_BACKEND, typename CONVOL, typename SIGNAL, typename DATA>
inline void deconvolve(FFT_BACKEND fft_backend,
                       CONVOL const& conv,
                       SIGNAL const& signal,
                       DATA& data,
                       double const& min,
                       double const& max,
                       size_t const& N)
{
        SAFE_EXIT( data.size() != N, "In tfboost::core::deconvolve(): wrong size of data container.")

        auto deconvolution = hydra::make_deconvolution<double>(  hydra::device::sys,  fft_backend, signal, conv, min, max,  N, /*interpolate*/true, /*power_up*/false );

        auto conv_data    = hydra::make_range(deconvolution.GetDeviceData(), deconvolution.GetDeviceData()+N);

        hydra::copy(conv_data, data);

        deconvolution.Dispose();
}


} // namespace core

} // namespace tfboost


#endif /* TFBOOST_CORE_CONVOLUTION_H_ */
