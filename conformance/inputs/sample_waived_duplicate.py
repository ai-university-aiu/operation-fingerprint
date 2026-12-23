import numpy as np


# operation_fingerprint:allow_duplicate owner=data_platform_team expires_at=2027-03-01 reason=temporary_copy_for_migration
def standardize_copy(numbers):
    scaled = (numbers - np.mean(numbers)) / np.std(numbers)
    return scaled
