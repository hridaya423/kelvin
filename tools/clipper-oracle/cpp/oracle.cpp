// C ABI over the vendored Clipper2 of KiCad 10.0.8, used only as a test oracle for the Rust port.
// Inputs and outputs are flat int64 arrays; see tools/clipper-oracle/src/wire.rs for the layout.

#include "clipper2/clipper.h"

#include <chrono>
#include <cstring>
#include <vector>

using namespace Clipper2Lib;

namespace
{
std::vector<int64_t> g_out;

struct Reader
{
    const int64_t* p;
    int64_t        next() { return *p++; }
    double         next_f()
    {
        int64_t bits = next();
        double  d;
        std::memcpy( &d, &bits, 8 );
        return d;
    }
    Path64 path()
    {
        Path64  r;
        int64_t n = next();
        r.reserve( n );
        for( int64_t i = 0; i < n; ++i )
        {
            int64_t x = next(), y = next(), z = next();
            r.emplace_back( x, y, z );
        }
        return r;
    }
    Paths64 paths()
    {
        Paths64 r;
        int64_t n = next();
        for( int64_t i = 0; i < n; ++i )
            r.push_back( path() );
        return r;
    }
    PathsD paths_d()
    {
        PathsD  r;
        int64_t n = next();
        for( int64_t i = 0; i < n; ++i )
        {
            PathD   pd;
            int64_t m = next();
            for( int64_t j = 0; j < m; ++j )
            {
                double  x = next_f(), y = next_f();
                int64_t z = next();
                pd.emplace_back( x, y, z );
            }
            r.push_back( pd );
        }
        return r;
    }
};

void put( int64_t v ) { g_out.push_back( v ); }

void put_f( double d )
{
    int64_t bits;
    std::memcpy( &bits, &d, 8 );
    put( bits );
}

void put_path( const Path64& p )
{
    put( (int64_t) p.size() );
    for( const Point64& pt : p )
    {
        put( pt.x );
        put( pt.y );
        put( pt.z );
    }
}

void put_paths( const Paths64& ps )
{
    put( (int64_t) ps.size() );
    for( const Path64& p : ps )
        put_path( p );
}

void put_path_d( const PathD& p )
{
    put( (int64_t) p.size() );
    for( const PointD& pt : p )
    {
        put_f( pt.x );
        put_f( pt.y );
        put( pt.z );
    }
}

void put_paths_d( const PathsD& ps )
{
    put( (int64_t) ps.size() );
    for( const PathD& p : ps )
        put_path_d( p );
}

void put_tree( const PolyPath64& node )
{
    put_path( node.Polygon() );
    put( (int64_t) node.Count() );
    for( const auto& child : node )
        put_tree( *child );
}

void put_tree_d( const PolyPathD& node )
{
    put_path_d( node.Polygon() );
    put( (int64_t) node.Count() );
    for( const auto& child : node )
        put_tree_d( *child );
}

uint64_t g_zcount = 0;

void z_hash( int64_t a, int64_t b, int64_t c, int64_t d, int64_t x, int64_t y, int64_t& z )
{
    ++g_zcount;
    uint64_t h = (uint64_t) a * 3u + (uint64_t) b * 5u + (uint64_t) c * 7u + (uint64_t) d * 11u
                 + (uint64_t) x * 13u + (uint64_t) y * 17u + (uint64_t) z * 19u + g_zcount * 1000003u;
    z = (int64_t) ( h & 0xFFFFFFFFFFFFull );
}

void z_cb64( const Point64& e1b, const Point64& e1t, const Point64& e2b, const Point64& e2t, Point64& pt )
{
    z_hash( e1b.z, e1t.z, e2b.z, e2t.z, pt.x, pt.y, pt.z );
}

int64_t bits( double d )
{
    int64_t b;
    std::memcpy( &b, &d, 8 );
    return b;
}

void z_cb_d( const PointD& e1b, const PointD& e1t, const PointD& e2b, const PointD& e2t, PointD& pt )
{
    z_hash( e1b.z ^ bits( e1b.x ), e1t.z ^ bits( e1t.y ), e2b.z, e2t.z, bits( pt.x ), bits( pt.y ), pt.z );
}

using Clock = std::chrono::steady_clock;

int64_t ns_since( Clock::time_point t0 )
{
    return std::chrono::duration_cast<std::chrono::nanoseconds>( Clock::now() - t0 ).count();
}

void op_boolean( Reader& r )
{
    ClipType ct = (ClipType) r.next();
    FillRule fr = (FillRule) r.next();
    int64_t  flags = r.next();
    int64_t  pip = r.next();
    Paths64  subj = r.paths();
    Paths64  open_subj = r.paths();
    Paths64  clip = r.paths();

    g_zcount = 0;
    auto       t0 = Clock::now();
    Clipper64  c;
    c.PreserveCollinear( flags & 1 );
    c.ReverseSolution( flags & 2 );
    c.PipIndexThreshold( (size_t) pip );
    if( flags & 8 )
        c.SetZCallback( z_cb64 );
    c.AddSubject( subj );
    c.AddOpenSubject( open_subj );
    c.AddClip( clip );
    Paths64    open;
    bool       ok;
    PolyTree64 tree;
    Paths64    closed;
    if( flags & 4 )
        ok = c.Execute( ct, fr, tree, open );
    else
        ok = c.Execute( ct, fr, closed, open );
    int64_t ns = ns_since( t0 );

    put( ns );
    put( ok );
    if( flags & 4 )
        put_tree( tree );
    else
        put_paths( closed );
    put_paths( open );
    put( (int64_t) g_zcount );
}

void op_offset( Reader& r )
{
    struct G
    {
        JoinType jt;
        EndType  et;
        Paths64  paths;
    };
    std::vector<G> groups;
    int64_t        ng = r.next();
    for( int64_t i = 0; i < ng; ++i )
    {
        G g;
        g.jt = (JoinType) r.next();
        g.et = (EndType) r.next();
        g.paths = r.paths();
        groups.push_back( g );
    }
    double  delta = r.next_f();
    double  miter = r.next_f();
    double  arc_tol = r.next_f();
    int64_t flags = r.next();

    g_zcount = 0;
    auto          t0 = Clock::now();
    ClipperOffset co( miter, arc_tol, flags & 1, flags & 2 );
    for( const G& g : groups )
        co.AddPaths( g.paths, g.jt, g.et );
    if( flags & 8 )
        co.SetZCallback( z_cb64 );
    if( flags & 16 )
    {
        double base = delta;
        co.SetDeltaCallback(
                [base]( const Path64& path, const PathD&, size_t j, size_t k )
                {
                    int64_t m = ( ( path[j].x ^ path[k].y ) & 3 ) + (int64_t) ( ( j + k ) % 2 );
                    return base * ( 0.5 + 0.25 * (double) m );
                } );
    }
    PolyTree64 tree;
    Paths64    sol;
    if( flags & 4 )
        co.Execute( delta, tree );
    else
        co.Execute( delta, sol );
    int64_t ns = ns_since( t0 );

    put( ns );
    if( flags & 4 )
        put_tree( tree );
    else
        put_paths( sol );
    put( (int64_t) g_zcount );
}

void op_rectclip( Reader& r )
{
    int64_t l = r.next(), t = r.next(), rt = r.next(), b = r.next();
    int64_t lines = r.next();
    Paths64 paths = r.paths();
    Rect64  rect( l, t, rt, b );
    auto    t0 = Clock::now();
    Paths64 sol = lines ? RectClipLines( rect, paths ) : RectClip( rect, paths );
    int64_t ns = ns_since( t0 );
    put( ns );
    put_paths( sol );
}

void op_minkowski( Reader& r )
{
    int64_t sum = r.next(), closed = r.next();
    Path64  pattern = r.path();
    Path64  path = r.path();
    auto    t0 = Clock::now();
    Paths64 sol = sum ? MinkowskiSum( pattern, path, closed ) : MinkowskiDiff( pattern, path, closed );
    int64_t ns = ns_since( t0 );
    put( ns );
    put_paths( sol );
}

void op_simplify( Reader& r )
{
    double  eps = r.next_f();
    int64_t closed = r.next();
    Paths64 paths = r.paths();
    auto    t0 = Clock::now();
    Paths64 sol = SimplifyPaths( paths, eps, closed );
    int64_t ns = ns_since( t0 );
    put( ns );
    put_paths( sol );
}

void op_boolean_d( Reader& r )
{
    ClipType ct = (ClipType) r.next();
    FillRule fr = (FillRule) r.next();
    int      precision = (int) r.next();
    int64_t  flags = r.next();
    PathsD   subj = r.paths_d();
    PathsD   open_subj = r.paths_d();
    PathsD   clip = r.paths_d();

    g_zcount = 0;
    auto t0 = Clock::now();
    try
    {
        ClipperD c( precision );
        c.PreserveCollinear( flags & 1 );
        c.ReverseSolution( flags & 2 );
        if( flags & 8 )
            c.SetZCallback( z_cb_d );
        c.AddSubject( subj );
        c.AddOpenSubject( open_subj );
        c.AddClip( clip );
        PathsD    open, closed;
        PolyTreeD tree;
        bool      ok;
        if( flags & 4 )
            ok = c.Execute( ct, fr, tree, open );
        else
            ok = c.Execute( ct, fr, closed, open );
        int64_t ns = ns_since( t0 );
        put( ns );
        put( 0 );
        put( ok );
        if( flags & 4 )
            put_tree_d( tree );
        else
            put_paths_d( closed );
        put_paths_d( open );
        put( (int64_t) g_zcount );
    }
    catch( const Clipper2Exception& e )
    {
        put( ns_since( t0 ) );
        put( 1 );
        put( (int64_t) std::strlen( e.what() ) );
    }
}

void op_inflate_d( Reader& r )
{
    PathsD   paths = r.paths_d();
    double   delta = r.next_f();
    JoinType jt = (JoinType) r.next();
    EndType  et = (EndType) r.next();
    double   miter = r.next_f();
    int      precision = (int) r.next();
    double   arc_tol = r.next_f();
    auto     t0 = Clock::now();
    try
    {
        PathsD  sol = InflatePaths( paths, delta, jt, et, miter, precision, arc_tol );
        int64_t ns = ns_since( t0 );
        put( ns );
        put( 0 );
        put_paths_d( sol );
    }
    catch( const Clipper2Exception& e )
    {
        put( ns_since( t0 ) );
        put( 1 );
        put( (int64_t) std::strlen( e.what() ) );
    }
}

struct SortItem
{
    int64_t y, x, id;
};

void op_sort( Reader& r )
{
    int64_t               n = r.next();
    std::vector<SortItem> v;
    for( int64_t i = 0; i < n; ++i )
    {
        int64_t y = r.next(), x = r.next();
        v.push_back( { y, x, i } );
    }
    auto t0 = Clock::now();
    std::sort( v.begin(), v.end(),
               []( const SortItem& a, const SortItem& b )
               { return ( a.y == b.y ) ? ( a.x < b.x ) : ( a.y > b.y ); } );
    put( ns_since( t0 ) );
    for( const SortItem& s : v )
        put( s.id );
}
} // namespace

extern "C" int64_t oracle_run( const int64_t* input, const int64_t** output )
{
    g_out.clear();
    Reader r{ input };
    switch( r.next() )
    {
    case 1: op_boolean( r ); break;
    case 2: op_offset( r ); break;
    case 3: op_rectclip( r ); break;
    case 4: op_minkowski( r ); break;
    case 5: op_simplify( r ); break;
    case 6: op_boolean_d( r ); break;
    case 7: op_inflate_d( r ); break;
    case 8: op_sort( r ); break;
    default: return -1;
    }
    *output = g_out.data();
    return (int64_t) g_out.size();
}
