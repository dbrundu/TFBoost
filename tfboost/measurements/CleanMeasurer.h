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
 *  CleanMeasurer.h
 *
 *  Created on: 2026
 *      Author: Davide Brundu
 */

#ifndef TFBOOST_MEASUREMENTS_CLEANMEASURER_H_
#define TFBOOST_MEASUREMENTS_CLEANMEASURER_H_

#include <iostream>

#include <tfboost/Types.h>
#include <tfboost/Utils.h>
#include <tfboost/Initializer.h>
#include <tfboost/Algorithms.h>
#include <tfboost/core/Signal.h>
#include <tfboost/measurements/IMeasurement.h>


namespace tfboost {

namespace measurements {

/*
 *  @class CleanMeasurer
 *
 *  The no-noise measurement pass: timing (LE / CFD / reference-method), peak
 *  value and time, slopes and voltages on thresholds, computed directly on the
 *  convoluted (un-noised) signal. Sets the empty-event flag and exposes the
 *  leading-edge / constant-fraction indices for the subsequent noisy pass.
 */
class CleanMeasurer : public IMeasurement {

public:

    const char* name() const override { return "CleanMeasurement"; }

    Measures_t measure(core::Signal const& sig, MeasureContext& mctx) const override
    {
        ConfigParser const& c = mctx.c;

        Measures_t m = tfboost::MeasuresInitializer::get_values();

        // reject "empty" events (amplitude below the rejection threshold)
        if( tfboost::algo::LeadingEdge(sig.amplitude(), c.LE_reject_nonoise) == sig.size() )
        {
            mctx.valid = false;
            return m;
        }

        size_t TOA_LE      = tfboost::algo::LeadingEdge(sig.amplitude(), c.LEthr);
        m[_toa_le]         = tfboost::algo::ValueAt(sig.time(), TOA_LE);

        size_t TimeAtPeak  = tfboost::algo::GetTimeAtPeak(sig.amplitude());
        m[_tpeak]          = sig.time()[TimeAtPeak] ;

        m[_vpeak]          = tfboost::algo::GetVAtPeak(sig.amplitude());

        size_t TOA_CFD     = tfboost::algo::ConstantFraction(sig.amplitude(), c.CFD_fr, m[_vpeak]);
        m[_toa_cfd]        = tfboost::algo::ValueAt(sig.time(), TOA_CFD);

        auto rm            = tfboost::algo::TimeRefMethod( sig.amplitude(), sig.time(), m[_vpeak], c.RM_delay, c.bound_fit, /*noise?*/false, /*plot?*/false );
        m[_toa_rm]         = std::get<0>( rm );
        m[_dvdt_rm]        = tfboost::algo::InUnits( std::get<2>( rm ), 1e-6 );
        m[_vonth_rm]       = std::get<1>( rm );

        m[_dvdt_le]        = tfboost::algo::InUnits( tfboost::algo::SlopeOnThrs(sig.amplitude(), TOA_LE), 1e-6 * mctx.SampRate );
        m[_dvdt_cfd]       = tfboost::algo::InUnits( tfboost::algo::SlopeOnThrs(sig.amplitude(), TOA_CFD), 1e-6 * mctx.SampRate );

        m[_vonth_le]       = tfboost::algo::ValueAt(sig.amplitude(), TOA_LE);
        m[_vonth_cfd]      = tfboost::algo::ValueAt(sig.amplitude(), TOA_CFD);

        // adding the time-tagger resolution
        if(c.TimeReferenceResolution)
            for(auto key : {_toa_le, _tpeak, _toa_cfd, _toa_rm, _tot} )
                if(m[key] > -1.0) m[key] += mctx.TR_res;

        mctx.toa_le_idx  = TOA_LE;
        mctx.toa_cfd_idx = TOA_CFD;
        mctx.valid       = true;

        return m;
    }


    void print(Measures_t const& m, MeasureContext const& /*mctx*/) const override
    {
        RULE_LINE_LIGHT;
        std::cout << _START_INFO_;
        std::cout << "Measurements without noise:\n";
        std::cout << _END_INFO_;
        std::cout << "Time on thresholds (LE)  = " << m[_toa_le]    << " (s)\n";
        std::cout << "Time on thresholds (CFD) = " << m[_toa_cfd]   << " (s)\n";
        std::cout << "Time on thresholds (RM)  = " << m[_toa_rm]    << " (s)\n";
        std::cout << "V on thresholds (CFD)    = " << m[_vonth_cfd] << " (V)\n";
        std::cout << "V on thresholds (LE)     = " << m[_vonth_le]  << " (V)\n";
        std::cout << "V on thresholds (RM)     = " << m[_vonth_rm]  << " (V)\n";
        std::cout << "Tpeak                    = " << m[_tpeak]     << " (s)\n";
        std::cout << "Vpeak                    = " << m[_vpeak]     << " (V)\n";
        std::cout << "dv/dt (CFD)              = " << m[_dvdt_cfd]  << " (uV/ps)\n";
        std::cout << "dv/dt (LE)               = " << m[_dvdt_le]   << " (uV/ps)\n";
        std::cout << "dv/dt (RM)               = " << m[_dvdt_rm]   << " (uV/ps)\n";
    }

};

} // namespace measurements

} // namespace tfboost

#endif /* TFBOOST_MEASUREMENTS_CLEANMEASURER_H_ */
