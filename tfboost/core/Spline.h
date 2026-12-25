/*----------------------------------------------------------------------------
 *
 *   Copyright (C) 2026 Davide Brundu, Gian Matteo Cossu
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
 *  Spline.h
 *
 *  Created on: 25/12/2026
 *      Author: Davide Brundu
 */

#ifndef TFBOOST_CORE_SPLINE_H_
#define TFBOOST_CORE_SPLINE_H_

#include <hydra/detail/Config.h>
#include <hydra/Types.h>
#include <hydra/Function.h>
#include <hydra/Spline.h>

#include <tfboost/Utils.h>


namespace tfboost {

namespace core {

/*
 *  @class SplineFunctor
 *
 *  Interpolates the points (x_i, y_i) with Hydra's monotonic cubic spline
 *  (M. Steffen, Astron. Astrophys. 239, 443-450, 1990).
 *
 *  Use it instead of hydra::SplineFunctor. To interpolate in [x_i, x_i+1], that
 *  one also reads the points i-1 and i+2, and in the last interval i+2 is past
 *  the end of the arrays. Whatever is in memory there enters the result: when it
 *  is a NaN, one bad sample spreads to the whole signal through the FFT.
 *
 *  Hydra's spline also extrapolates outside the points with the cubic of the
 *  nearest interval, which grows without limit. For a transfer function read from
 *  a file, that gives a large response at negative times.
 *
 *  Here the missing point is replaced by one that continues the last value at
 *  the same step, the result is zero before x_0, and the last value is held
 *  after x_N-1. Everywhere else the result is the same as Hydra's, bit by bit.
 *
 *  The points are not copied: they must outlive the functor.
 */
template<typename IteratorX, typename IteratorY, typename ArgType, typename Signature=double(ArgType)>
class SplineFunctor: public hydra::BaseFunctor< SplineFunctor<IteratorX, IteratorY, ArgType>, Signature, 0>
{

    using ThisBaseFunctor = hydra::BaseFunctor< SplineFunctor<IteratorX, IteratorY, ArgType>, Signature, 0>;

public:

    SplineFunctor() = delete;

    SplineFunctor(IteratorX x, IteratorY y, size_t size):
        ThisBaseFunctor(), fX(x), fY(y), fSize(size)
    {}

    __hydra_dual__
    SplineFunctor(SplineFunctor<IteratorX, IteratorY, ArgType> const& other):
        ThisBaseFunctor(other), fX(other.fX), fY(other.fY), fSize(other.fSize)
    {}

    __hydra_dual__
    SplineFunctor& operator=(SplineFunctor<IteratorX, IteratorY, ArgType> const& other)
    {
        if(this == &other) return *this;
        ThisBaseFunctor::operator=(other);
        fX    = other.fX;
        fY    = other.fY;
        fSize = other.fSize;
        return *this;
    }


    __hydra_dual__ inline
    double Evaluate(ArgType x) const
    {
        if(fSize == 0 || x < double(fX[0])) return 0.0;

        const size_t last = fSize-1;

        // beyond the last point, or a single point
        if(last == 0 || !(x < double(fX[last]))) return fY[last];

        // x is in [x_i, x_i+1], so that i+1 <= last
        const size_t above = hydra::detail::spline::lower_bound(fX, fX+fSize, x) - fX;
        const size_t i     = above>0 ? above-1 : 0;
        const size_t im    = i>0 ? i-1 : i;

        const double x_i = fX[i],  x_ip = fX[i+1];
        const double y_i = fY[i],  y_ip = fY[i+1];

        const bool   inside = i+2 <= last;
        const double x_ipp  = inside ? double(fX[i+2]) : x_ip + (x_ip-x_i);
        const double y_ipp  = inside ? double(fY[i+2]) : y_ip;

        const double X[4] = { fX[im], x_i, x_ip, x_ipp };
        const double Y[4] = { fY[im], y_i, y_ip, y_ipp };

        return hydra::detail::spline::cubic_spline<double>(i, fSize, X, Y, x);
    }


private:

    IteratorX fX;
    IteratorY fY;
    size_t    fSize;
};



/*
 *  Interpolate the points (x[i], y[i]). The two containers have the same size,
 *  and x is in increasing order.
 */
template<typename ArgType, typename IterableX, typename IterableY>
inline auto make_spline(IterableX const& x, IterableY const& y)
{
    SAFE_EXIT( x.size() != y.size(), "In tfboost::core::make_spline(): x and y have different sizes.")

    return SplineFunctor<decltype(x.begin()), decltype(y.begin()), ArgType>(x.begin(), y.begin(), x.size());
}


} // namespace core

} // namespace tfboost

#endif /* TFBOOST_CORE_SPLINE_H_ */
