import math


class VECTOR3D:
    def __init__(self, x=None, y=None, z=None):
        if x is None and y is None and z is None:
            x = y = z = 0.0
        elif x is None or y is None or z is None:
            raise TypeError("Wrong number or type of arguments for overloaded function 'new_VECTOR3D'.")
        self.x = float(x)
        self.y = float(y)
        self.z = float(z)

    def __eq__(self, other):
        return isinstance(other, VECTOR3D) and (self.x, self.y, self.z) == (other.x, other.y, other.z)

    def __ne__(self, other):
        return not self == other

    __hash__ = None

    def __repr__(self):
        return f"VECTOR3D({self.x}, {self.y}, {self.z})"

    def Get(self):
        return (self.x, self.y, self.z)

    def Set(self, x, y, z):
        self.x, self.y, self.z = float(x), float(y), float(z)

    def SetAll(self, value):
        self.x = self.y = self.z = float(value)
        return VECTOR3D(self.x, self.y, self.z)

    def Cross(self, other):
        return VECTOR3D(self.y * other.z - self.z * other.y, self.z * other.x - self.x * other.z, self.x * other.y - self.y * other.x)

    def Dot(self, other):
        return self.x * other.x + self.y * other.y + self.z * other.z

    def EuclideanNorm(self):
        return math.sqrt(self.x * self.x + self.y * self.y + self.z * self.z)

    def Normalize(self):
        norm = self.EuclideanNorm()
        if not norm > 0.0:
            return VECTOR3D(self.x, self.y, self.z)
        self.x /= norm
        self.y /= norm
        self.z /= norm
        return VECTOR3D(self.x, self.y, self.z)
