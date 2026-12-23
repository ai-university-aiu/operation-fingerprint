import numpy as np


def standardize_by_hand(column_values):
    # The same z-score written out by hand, with names and layout changed.
    average = np.mean(column_values)
    spread = np.std(column_values)
    return (column_values - average) / spread
