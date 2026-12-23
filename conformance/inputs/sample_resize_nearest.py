import cv2


def shrink_picture_nearest(picture):
    return cv2.resize(picture, (224, 224), interpolation=cv2.INTER_NEAREST)
