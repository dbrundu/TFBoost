/*----------------------------------------------------------------------------
 *
 *   Copyright (C) 2020 Davide Brundu, Gianmatteo Cossu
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
 *
 *
 *  Created on: 07/05/2020
 *      Author: Davide Brundu
 */

#ifndef TFBOOST_READ_CONVOLUTION_INL_
#define TFBOOST_READ_CONVOLUTION_INL_

#include <concepts>

#include <tfboost/Utils.h>

namespace tfboost
{

    namespace detail
    {

        /*
         * The number in a column (from 0) of a line split into tokens. A line that
         * is too short ends the program with a message: the file name is part of it.
         */
        inline double ReadColumn(TObjArray const &tokens, int column, TString const &file)
        {
            const int Ncolumns = tokens.GetEntriesFast();

            SAFE_EXIT(column < 0 || column >= Ncolumns,
                      "In " << file << ": column " << column << " was requested (from 0), but a line has "
                            << Ncolumns << " column(s). Check the column, the token and the lines to skip.")

            return atof(((TObjString *)tokens.At(column))->GetString());
        }

        inline void PushBack_helper(std::vector<double> &data) {}

        template <typename Iterable, typename... Iterables>
        inline void PushBack_helper(std::vector<double> &data, Iterable &first, Iterables &...args)
        {
            first.push_back(data.back());
            if (!data.empty())
                data.pop_back();

            PushBack_helper(data, args...);
        }

        template <typename... Iterables, size_t N>
        requires(
            (N == sizeof...(Iterables)) &&
            (std::floating_point<typename Iterables::value_type> && ...)
        )
        inline void
        PushBackTokens(TString const &line,
                       TString const &token,
                       std::array<int, N> const &columns,
                       TString const &file,
                       Iterables &...args)
        {
            TObjArray *tokens = line.Tokenize(token.Data());

            std::vector<double> data(N);

            for (size_t i = 0; i < N; ++i)
            {
                data[i] = ReadColumn(*tokens, columns[i], file);
            }

            std::reverse(data.begin(), data.end());

            PushBack_helper(data, args...);

            tokens->Delete();
            delete tokens;
        }

        template <typename Iterable>
        requires std::floating_point<typename Iterable::value_type>
        inline void
        PushBackTokens(TString const &line,
                       TString const &token,
                       int const &column,
                       TString const &file,
                       Iterable &arg)
        {
            TObjArray *tokens = line.Tokenize(token.Data());

            double data = ReadColumn(*tokens, column, file);

            arg.push_back(data);

            tokens->Delete();
            delete tokens;
        }

    } // end detail

} // namespace tfboost

#endif
